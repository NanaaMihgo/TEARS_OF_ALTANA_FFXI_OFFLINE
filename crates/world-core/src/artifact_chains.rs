//! The six artifact chains: one weapon and five armor pieces for each starting
//! job, earned only through an authored offline route.
//!
//! The owned client resources this project uses expose no artifact item rows, so
//! every piece is an authored placeholder in the reserved own-ID block
//! `40000..40036`: labels, levels, DEF, DMG, delay, route sources, areas and
//! rewards are all engine policy read from `artifact-chains.txt`, not retail item
//! metadata or retail acquisition. The chest keys a coffer route consumes are
//! owned items the existing Kazham key encounters already drop
//! (`PalboroughChestKey` 1025, `GiddeusChestKey` 1026); the `GhelsbaChestKey`
//! (1024) opens no artifact coffer because every owned Fort Ghelsba population
//! holds only hostile actors.
//!
//! A piece is granted only through its authored route: a coffer opened with its
//! owned key, an actual won round against the named encounter, or the named quest
//! step. The evidence is a live validated area definition, so a caller cannot
//! invent the area, the actor or the actor's role, and each piece is claimed once
//! with the ordinary atomic candidate-bag pattern. The authored area is enforced
//! too: the live definition must carry the owned area ordinal of the step's area,
//! and every authored source is an actor that really exists in that population.
//! No command grants a piece. The earned record is persisted in the appended ART1 extent as save revision
//! 103 / journal revision 89 and presented through the artifact HUD/interaction.
use crate::{
    area::{Definition, Role},
    equipment::Weapon,
    inventory::{Bag, Item},
    jobs::{Career, Job},
    loadout::Armor,
    melee_skills::Skill,
    practice::{Opponent, Outcome, Round},
};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/artifact-chains.txt");
/// Independent artifact record extent; no frozen JAB/JAH/JAM/TRT/THF/MHH/FAL/MRT
/// extent widens.
pub const RECORD_SIZE: usize = 32;
pub const CHAINS: usize = 6;
pub const PIECES: usize = 6;
pub const STEPS: usize = CHAINS * PIECES;
/// Reserved own item-ID block for the authored placeholder pieces.
pub const ITEM_BASE: u32 = 40_000;

/// One job's artifact chain. It owns the matching main job's six pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Chain {
    Warrior = 1,
    Monk = 2,
    WhiteMage = 3,
    BlackMage = 4,
    RedMage = 5,
    Thief = 6,
}
impl Chain {
    pub const EVERY: [Self; CHAINS] = [
        Self::Warrior,
        Self::Monk,
        Self::WhiteMage,
        Self::BlackMage,
        Self::RedMage,
        Self::Thief,
    ];
    pub fn job(self) -> Job {
        match self {
            Self::Warrior => Job::Warrior,
            Self::Monk => Job::Monk,
            Self::WhiteMage => Job::WhiteMage,
            Self::BlackMage => Job::BlackMage,
            Self::RedMage => Job::RedMage,
            Self::Thief => Job::Thief,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Warrior => "war",
            Self::Monk => "mnk",
            Self::WhiteMage => "whm",
            Self::BlackMage => "blm",
            Self::RedMage => "rdm",
            Self::Thief => "thf",
        }
    }
    fn from_key(key: &str) -> Option<Self> {
        Self::EVERY.into_iter().find(|c| c.key() == key)
    }
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|c| *c as u8 == id)
            .ok_or_else(|| "Unknown artifact chain".into())
    }
}

/// One position of a chain. The weapon is the main-hand piece; the five armor
/// pieces cover the ordinary defense slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Piece {
    Weapon = 1,
    Head = 2,
    Body = 3,
    Hands = 4,
    Legs = 5,
    Feet = 6,
}
impl Piece {
    pub const EVERY: [Self; PIECES] = [
        Self::Weapon,
        Self::Head,
        Self::Body,
        Self::Hands,
        Self::Legs,
        Self::Feet,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::Weapon => "main",
            Self::Head => "head",
            Self::Body => "body",
            Self::Hands => "hands",
            Self::Legs => "legs",
            Self::Feet => "feet",
        }
    }
    /// The existing equipment slot an earned piece occupies. The main hand is
    /// the ordinary weapon slot, so no new equipment position is introduced.
    pub fn slot(self) -> crate::loadout::Slot {
        match self {
            Self::Weapon => crate::loadout::Slot::Main,
            Self::Head => crate::loadout::Slot::Head,
            Self::Body => crate::loadout::Slot::Body,
            Self::Hands => crate::loadout::Slot::Hands,
            Self::Legs => crate::loadout::Slot::Legs,
            Self::Feet => crate::loadout::Slot::Feet,
        }
    }
    pub fn is_armor(self) -> bool {
        self != Self::Weapon
    }
    fn from_key(key: &str) -> Option<Self> {
        Self::EVERY.into_iter().find(|p| p.key() == key)
    }
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|p| *p as u8 == id)
            .ok_or_else(|| "Unknown artifact piece".into())
    }
}

/// How one piece is earned. Every route needs live world evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Route {
    /// A named coffer in a named area, opened with the chain's owned chest key.
    Coffer = 1,
    /// A named hostile encounter that must actually be won.
    Encounter = 2,
    /// A named quest step at its NPC in its area.
    Quest = 3,
}
impl Route {
    pub const EVERY: [Self; 3] = [Self::Coffer, Self::Encounter, Self::Quest];
    pub fn key(self) -> &'static str {
        match self {
            Self::Coffer => "coffer",
            Self::Encounter => "encounter",
            Self::Quest => "quest",
        }
    }
    /// The role the named source must hold in its live area.
    pub fn role(self) -> Role {
        match self {
            Self::Coffer | Self::Quest => Role::Interactable,
            Self::Encounter => Role::Hostile,
        }
    }
    fn from_key(key: &str) -> Option<Self> {
        Self::EVERY.into_iter().find(|r| r.key() == key)
    }
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|r| *r as u8 == id)
            .ok_or_else(|| "Unknown artifact route".into())
    }
}

/// One authored row: the piece, the route that earns it and the reward.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub chain: Chain,
    pub piece: Piece,
    pub item: Item,
    /// Main-job level gate for this piece.
    pub level: u8,
    pub route: Route,
    /// The named NPC, coffer or encounter that runs the route.
    pub source: String,
    /// The named area the route happens in.
    pub area: String,
    /// The owned chest key a coffer consumes; absent for the other routes.
    pub key: Option<Item>,
    /// Weapon-skill family of the main-hand piece; absent for armor.
    pub family: Option<Skill>,
    /// Authored DEF for armor, zero for the weapon.
    pub defense: u16,
    /// Authored DMG for the weapon, zero for armor.
    pub damage: u16,
    /// Authored weapon delay in own ticks, zero for armor.
    pub delay: u16,
    /// The earned reward: the piece label with its punctuation removed.
    pub reward: String,
}

/// The closed route shape: every chain runs the same six positions in order.
pub fn route_for(piece: Piece) -> Route {
    match piece {
        Piece::Weapon => Route::Quest,
        Piece::Head | Piece::Hands | Piece::Feet => Route::Coffer,
        Piece::Body | Piece::Legs => Route::Encounter,
    }
}

/// The owned area ordinal of one authored route. A live definition must carry
/// this ordinal for its route step to be earned there.
pub fn area_ordinal(step: &Step) -> u16 {
    AREAS
        .iter()
        .find(|(name, _)| normalized(name) == normalized(&step.area))
        .expect("validated artifact area")
        .1
}

/// Whether this live definition is the step's own authored area.
pub fn in_authored_area(step: &Step, area: &Definition) -> bool {
    area.binding().area_ordinal == area_ordinal(step)
}

/// The reserved own item identity of one position.
pub fn item_id(chain: Chain, piece: Piece) -> u32 {
    ITEM_BASE + (chain as u8 as u32 - 1) * PIECES as u32 + (piece as u8 as u32 - 1)
}

/// Case- and punctuation-insensitive comparison form for authored names.
fn normalized(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Each owned chest key opens only the authored coffers of its own area. The
/// Ghelsba key is absent because no owned Fort Ghelsba population holds an
/// interactable actor for a coffer route.
const CHEST_KEYS: [(Item, &str, &str); 2] = [
    (Item::PalboroughChestKey, "palborough", "Palborough_Mines"),
    (Item::GiddeusChestKey, "giddeus", "Giddeus"),
];

/// The owned areas the authored routes happen in. The ordinal is the area
/// identity a live definition carries in its binding; `landscapes::validate`
/// binds that ordinal to the verified scene, so the same number cannot stand in
/// for another landscape. Every one of these areas holds the route actors named
/// in the content source.
const AREAS: [(&str, u16); 12] = [
    ("Southern_San_dOria", 230),
    ("Chateau_d_Oraguille", 233),
    ("Port_Jeuno", 246),
    ("Fort_Ghelsba", 141),
    ("Palborough_Mines", 143),
    ("Giddeus", 145),
    ("Ordelles_Caves", 193),
    ("Temple_of_Uggalepih", 159),
    ("Batallia_Downs", 105),
    ("Valkurm_Dunes", 103),
    ("La_Theine_Plateau", 102),
    ("Xarcabard", 112),
];

fn family_from_key(token: &str) -> Option<Skill> {
    Some(match token {
        "handtohand" => Skill::HandToHand,
        "dagger" => Skill::Dagger,
        "sword" => Skill::Sword,
        "axe" => Skill::Axe,
        "club" => Skill::Club,
        "staff" => Skill::Staff,
        _ => return None,
    })
}

fn name_ok(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= 32
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'\'')
}

fn parse_body(text: &str) -> Result<Vec<Step>, String> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_ARTIFACT_CHAINS 1") {
        return Err("Unknown artifact-chain header".into());
    }
    let mut rows: Vec<Step> = Vec::new();
    let mut record = false;
    for line in lines.filter(|l| !l.is_empty()) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields[0] {
            "record" => {
                if fields
                    != [
                        "record",
                        "ART1",
                        "revision1",
                        "six-chains",
                        "earned-not-granted",
                        "authored-placeholders",
                        "offline-routes",
                    ]
                    || record
                {
                    return Err("Unknown artifact record line".into());
                }
                record = true;
            }
            "policy" => {}
            "piece" => {
                if fields.len() != 14 {
                    return Err("Malformed artifact row".into());
                }
                let chain = Chain::from_key(fields[1]).ok_or("Unknown artifact chain")?;
                let piece = Piece::from_key(fields[2]).ok_or("Unknown artifact piece")?;
                let number = |at: usize| -> Result<u32, String> {
                    fields[at]
                        .parse::<u32>()
                        .map_err(|_| "Invalid artifact number".to_string())
                };
                let item = Item::decode(number(3)?)?;
                if crate::artifact_gear::former_id(item) != item_id(chain, piece) {
                    return Err("Artifact row is outside the reserved own item block".into());
                }
                let level: u8 = number(4)?
                    .try_into()
                    .map_err(|_| "Invalid artifact level")?;
                let route = Route::from_key(fields[5]).ok_or("Unknown artifact route")?;
                if route != route_for(piece) {
                    return Err("Artifact route differs from its position".into());
                }
                let (source, area_token) = (fields[6], fields[7]);
                if !name_ok(source) || !name_ok(area_token) {
                    return Err("Invalid artifact source/area name".into());
                }
                if !AREAS
                    .iter()
                    .any(|(name, _)| normalized(name) == normalized(area_token))
                {
                    return Err("Unknown artifact area".into());
                }
                let zone = match fields[8] {
                    "none" => None,
                    token => Some(
                        *CHEST_KEYS
                            .iter()
                            .find(|(_, k, _)| *k == token)
                            .ok_or("Unknown artifact chest key")?,
                    ),
                };
                if zone.is_some() != (route == Route::Coffer) {
                    return Err("Only a coffer route consumes a chest key".into());
                }
                if zone.is_some_and(|(_, _, area)| normalized(area) != normalized(area_token)) {
                    return Err("A coffer key belongs to its own authored area".into());
                }
                let family = match fields[9] {
                    "none" => None,
                    token => Some(family_from_key(token).ok_or("Unknown artifact weapon family")?),
                };
                if family.is_some() == piece.is_armor() {
                    return Err("Only the main-hand piece carries a weapon family".into());
                }
                let defense: u16 = number(10)?.try_into().map_err(|_| "Invalid artifact DEF")?;
                let damage: u16 = number(11)?.try_into().map_err(|_| "Invalid artifact DMG")?;
                let delay: u16 = number(12)?
                    .try_into()
                    .map_err(|_| "Invalid artifact delay")?;
                let reward = fields[13];
                if !name_ok(reward)
                    || normalized(reward) != normalized(crate::artifact_gear::former_label(item))
                    || rows.iter().any(|r| r.item == item)
                {
                    return Err("Artifact reward does not match its own item, or repeats it".into());
                }
                let coherent = if piece.is_armor() {
                    (1..=999).contains(&defense) && damage == 0 && delay == 0 && level >= 52
                } else {
                    defense == 0
                        && (1..=99).contains(&damage)
                        && (1..=999).contains(&delay)
                        && level >= 50
                };
                if !coherent || level > 75 {
                    return Err("Artifact row values do not match its position".into());
                }
                if rows.iter().any(|r| r.chain == chain && r.piece == piece) {
                    return Err("Duplicate artifact row".into());
                }
                rows.push(Step {
                    chain,
                    piece,
                    item,
                    level,
                    route,
                    source: source.into(),
                    area: area_token.into(),
                    key: zone.map(|(key, _, _)| key),
                    family,
                    defense,
                    damage,
                    delay,
                    reward: reward.into(),
                });
            }
            _ => return Err("Unknown artifact line".into()),
        }
    }
    if !record
        || rows.len() != STEPS
        || Chain::EVERY.into_iter().any(|chain| {
            Piece::EVERY
                .into_iter()
                .any(|piece| !rows.iter().any(|r| r.chain == chain && r.piece == piece))
        })
    {
        return Err("Artifact chains are incomplete".into());
    }
    Ok(rows)
}

pub fn tables() -> &'static [Step] {
    static ROWS: OnceLock<Vec<Step>> = OnceLock::new();
    ROWS.get_or_init(|| parse_body(SOURCE).expect("validated artifact chains"))
}

pub fn validate_definition() -> Result<(), String> {
    parse_body(SOURCE).map(|_| ())
}

pub fn identity() -> u64 {
    let mut bytes = b"own-artifact-chains-v1".to_vec();
    bytes.extend(SOURCE.as_bytes());
    crate::area::fingerprint(&bytes)
}

pub fn step(chain: Chain, piece: Piece) -> &'static Step {
    tables()
        .iter()
        .find(|s| s.chain == chain && s.piece == piece)
        .expect("validated artifact step")
}

/// One chain's six steps in position order.
pub fn chain_steps(chain: Chain) -> impl Iterator<Item = &'static Step> {
    tables().iter().filter(move |s| s.chain == chain)
}

/// The armor pieces as ordinary equipment definitions. Earned pieces therefore
/// equip, count and report DEF through the existing loadout consumers.
pub fn armor_catalog() -> &'static [Armor] {
    static DATA: OnceLock<Vec<Armor>> = OnceLock::new();
    DATA.get_or_init(|| {
        tables()
            .iter()
            .filter(|s| s.piece.is_armor())
            .map(|s| Armor {
                item: s.item,
                revision: 1,
                key: format!("gear.artifact.{}.{}", s.chain.key(), s.piece.key()),
                level: s.level,
                slots: 1 << s.piece.slot() as u8,
                jobs: 1 << s.chain.job() as u8,
                defense: s.defense,
                modifiers: [0; 7],
                buy: 0,
                sell: 0,
            })
            .map(crate::artifact_gear::armor)
            .collect()
    })
}

pub fn armor_definition(item: Item) -> Option<&'static Armor> {
    armor_catalog().iter().find(|a| a.item == item)
}

/// The main-hand pieces as ordinary weapon definitions.
pub fn weapon_catalog() -> &'static [Weapon] {
    static DATA: OnceLock<Vec<Weapon>> = OnceLock::new();
    DATA.get_or_init(|| {
        tables()
            .iter()
            .filter(|s| !s.piece.is_armor())
            .map(|s| Weapon {
                item: s.item,
                level: s.level,
                jobs: 1 << s.chain.job() as u8,
                damage: s.damage,
                client_delay: s.delay,
            })
            .map(crate::artifact_gear::weapon)
            .collect()
    })
}

pub fn weapon_definition(item: Item) -> Option<&'static Weapon> {
    weapon_catalog().iter().find(|w| w.item == item)
}

/// The weapon-skill family of an artifact main-hand piece.
pub fn family(item: Item) -> Option<Skill> {
    // The Black Mage's Casting Wand is a club; its table has a staff.
    tables()
        .iter()
        .find(|s| s.item == item)
        .and_then(|s| crate::artifact_gear::skill(item).or(s.family))
}

pub fn is_hand_to_hand(item: Item) -> bool {
    family(item) == Some(Skill::HandToHand)
}

/// The live world evidence for one authored route step. It is taken from a real
/// validated area definition and its own actors, never from a client payload.
#[derive(Clone, Copy, Debug)]
pub enum Live<'a> {
    /// The interactable coffer actor of the authored area.
    Coffer { area: &'a Definition, actor: u32 },
    /// The actual won round against the authored encounter actor.
    Encounter { area: &'a Definition, round: Round },
    /// The interactable quest NPC of the authored area.
    Quest { area: &'a Definition, actor: u32 },
}

impl Live<'_> {
    /// The route kind this evidence can satisfy.
    pub fn route(self) -> Route {
        match self {
            Self::Coffer { .. } => Route::Coffer,
            Self::Encounter { .. } => Route::Encounter,
            Self::Quest { .. } => Route::Quest,
        }
    }
}

fn live_actor<'a>(live: Live<'a>, step: &Step) -> Result<(&'a Definition, u32), &'static str> {
    if live.route() != step.route {
        return Err("This piece is not earned at that route");
    }
    match live {
        Live::Coffer { area, actor } | Live::Quest { area, actor } => Ok((area, actor)),
        Live::Encounter { area, round } => match round.opponent {
            Opponent::Area(actor) if round.outcome == Outcome::Won && round.enemy_hp == 0 => {
                Ok((area, actor))
            }
            _ => Err("The authored encounter is not won"),
        },
    }
}

/// Why this piece cannot be earned yet, without touching the world.
pub fn blocker(
    career: Career,
    bag: Bag,
    book: Book,
    chain: Chain,
    piece: Piece,
) -> Option<&'static str> {
    gate(career, bag, book, chain, piece, false)
}

/// The gates of a piece; those of its authored route (its own level and the
/// chest key) are not asked of one its quest hands out (`by_quest`).
fn gate(
    career: Career,
    bag: Bag,
    book: Book,
    chain: Chain,
    piece: Piece,
    by_quest: bool,
) -> Option<&'static str> {
    let step = step(chain, piece);
    if book.claimed(chain, piece) {
        return Some("This artifact piece is already earned");
    }
    if !crate::campaign::nation_play(career.campaign()) {
        return Some("Artifact chains require the San d'Oria campaign pack");
    }
    if career.main() != Some(chain.job()) || !career.equipment_enabled() {
        return Some("Artifact chains require their own main job");
    }
    if !by_quest && crate::melee_skills::career_level(career) < step.level {
        return Some("Main job level is below this artifact piece");
    }
    if !bag.expanded() {
        return Some("Artifact chains require the expanded campaign inventory");
    }
    if piece.is_armor() && !book.claimed(chain, Piece::Weapon) {
        return Some("Earn this chain's artifact weapon first");
    }
    if bag.count(step.item) != 0 {
        return Some("This artifact piece is already owned");
    }
    if !by_quest && step.key.is_some_and(|key| bag.count(key) == 0) {
        return Some("The authored chest key is not owned");
    }
    None
}

/// Why this live world evidence cannot earn this piece, without mutating.
pub fn live_blocker(step: &Step, live: Live<'_>) -> Option<&'static str> {
    let (area, actor) = match live_actor(live, step) {
        Ok(found) => found,
        Err(reason) => return Some(reason),
    };
    if crate::landscapes::validate(area).is_err() {
        return Some("The route area is not the verified landscape");
    }
    if !in_authored_area(step, area) {
        return Some("This piece is not earned in this area");
    }
    let Some(actor) = area.actor(actor) else {
        return Some("The authored source is absent from this area");
    };
    if actor.role != step.route.role() {
        return Some("The authored source holds the wrong role in this area");
    }
    if normalized(&actor.name) != normalized(&step.source) {
        return Some("This area does not hold the authored source");
    }
    None
}

/// The only way a piece is earned. The candidate bag and the record are published
/// together, so a missing key, a full inventory or a non-route caller changes
/// nothing. A repeated claim is an ordinary no-op.
pub fn claim(
    career: Career,
    bag: &mut Bag,
    book: &mut Book,
    chain: Chain,
    piece: Piece,
    live: Live<'_>,
) -> Result<Option<Item>, String> {
    validate_definition()?;
    let step = step(chain, piece);
    if book.claimed(chain, piece) {
        return Ok(None);
    }
    if let Some(reason) = blocker(career, *bag, *book, chain, piece) {
        return Err(reason.into());
    }
    if let Some(reason) = live_blocker(step, live) {
        return Err(reason.into());
    }
    let mut next = *bag;
    if let Some(key) = step.key {
        if !next.remove(key, 1) {
            return Err("The authored chest key is not owned".into());
        }
    }
    if !next.add(step.item, 1) {
        return Err("No inventory space for the earned artifact piece".into());
    }
    let mut earned = *book;
    earned.set(chain, piece);
    earned.validate()?;
    *bag = next;
    *book = earned;
    Ok(Some(step.item))
}

/// Why an original artifact quest cannot hand `piece` out yet: every gate of
/// [`blocker`] but the authored chest key (the quest stands in for the
/// coffer) and the piece's own level. Who could accept the quest can finish
/// it, as in the original: the level 52 boots of a level 50 quest wait in the
/// bag.
pub fn quest_blocker(
    career: Career,
    bag: Bag,
    book: Book,
    chain: Chain,
    piece: Piece,
) -> Option<&'static str> {
    gate(career, bag, book, chain, piece, true)
}

/// A chain's piece earned by its job's original artifact quest
/// (`crate::quest_log`, a quest of several steps with an `artifact` row):
/// the one other way a piece is earned. It keeps the gates of [`blocker`]
/// (the chain's own main job, the campaign pack, the expanded inventory, the
/// weapon first, once only) but the piece's level, and replaces the authored
/// route's place and chest key: the quest's last step is the evidence.
pub fn claim_by_quest(
    career: Career,
    bag: &mut Bag,
    book: &mut Book,
    chain: Chain,
    piece: Piece,
) -> Result<Option<Item>, String> {
    validate_definition()?;
    let step = step(chain, piece);
    if book.claimed(chain, piece) {
        return Ok(None);
    }
    if let Some(reason) = quest_blocker(career, *bag, *book, chain, piece) {
        return Err(reason.into());
    }
    let mut next = *bag;
    if !next.add(step.item, 1) {
        return Err("No inventory space for the earned artifact piece".into());
    }
    let mut earned = *book;
    earned.set(chain, piece);
    earned.validate()?;
    *bag = next;
    *book = earned;
    Ok(Some(step.item))
}

/// The earned pieces. This is the module's own record; nothing here is written to
/// a save yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    claimed: u64,
}

const CLAIMED_MASK: u64 = (1 << STEPS) - 1;

fn bit(chain: Chain, piece: Piece) -> u32 {
    (chain as u8 as u32 - 1) * PIECES as u32 + (piece as u8 as u32 - 1)
}

impl Book {
    pub fn claimed(self, chain: Chain, piece: Piece) -> bool {
        self.claimed & (1 << bit(chain, piece)) != 0
    }
    pub fn count(self) -> u32 {
        self.claimed.count_ones()
    }
    /// True when any piece is earned; the empty record encodes as zeros.
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn chain_count(self, chain: Chain) -> u32 {
        Piece::EVERY
            .into_iter()
            .filter(|piece| self.claimed(chain, *piece))
            .count() as u32
    }
    fn set(&mut self, chain: Chain, piece: Piece) {
        self.claimed |= 1 << bit(chain, piece);
    }
    pub fn validate(self) -> Result<(), String> {
        validate_definition()?;
        if self.claimed & !CLAIMED_MASK != 0 {
            return Err("Invalid artifact record; preserve save".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(b"ART1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16..24].copy_from_slice(&self.claimed.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        validate_definition()?;
        if b.len() != RECORD_SIZE {
            return Err("Unknown artifact extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"ART1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
        {
            return Err("Unknown artifact revision/source; preserve save".into());
        }
        let book = Self {
            claimed: u64::from_le_bytes(b[16..24].try_into().unwrap()),
        };
        book.validate()?;
        if book.encode() != *b {
            return Err("Noncanonical artifact encoding".into());
        }
        Ok(book)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        area::{Actor, Binding},
        campaign::Campaign,
        journey::Journey,
        loadout::Slot,
    };
    use glam::Vec3;

    /// The verified scene of one authored area ordinal; a live definition must
    /// carry it, so the tests use the same binding real content does.
    fn verified_scene(ordinal: u16) -> u64 {
        crate::landscapes::VERIFIED
            .iter()
            .find(|landscape| landscape.area == ordinal)
            .expect("verified landscape")
            .scene
    }

    fn reach(career: &mut Career, level: u8) {
        let progression = crate::campaign::progression().unwrap();
        let rules = crate::job_content::rules_for(*career).unwrap();
        let target = progression.threshold(level).unwrap();
        let current = progression
            .threshold(crate::melee_skills::career_level(*career))
            .unwrap();
        career.award(target - current, rules).unwrap();
    }
    /// A campaign career at an earned main-job level above the first cap.
    fn earned_career(job: Job, level: u8) -> Career {
        let mut career = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
        reach(&mut career, 15);
        career.unlock_first_limit_break().unwrap();
        career.unlock_mountains().unwrap();
        reach(&mut career, level);
        career
    }
    /// A live area holding exactly one actor with the authored name and role, in
    /// a chosen owned area.
    fn live_area_in(ordinal: u16, name: &str, role: Role) -> Definition {
        let actor = Actor {
            id: 0x0100_00a1,
            source_row: 11,
            name: name.into(),
            home: Vec3::ZERO,
            radius: 0.3,
            height: 1.8,
            role,
        };
        Definition::new_with_spawn(
            Binding {
                scene: verified_scene(ordinal),
                area_ordinal: ordinal,
                entity_slot: 21,
                entity_source: 31,
                area_source: 41,
            },
            vec![actor],
            Vec3::ZERO,
        )
        .unwrap()
    }
    /// A live area holding exactly one actor with the step's own source and role,
    /// in the step's own authored area.
    fn live_area(step: &Step) -> Definition {
        live_area_in(area_ordinal(step), &step.source, step.route.role())
    }
    /// The live evidence one authored step needs, taken from its own area.
    fn evidence<'a>(step: &Step, area: &'a Definition) -> Live<'a> {
        let actor = area.actors()[0].id;
        match step.route {
            Route::Coffer => Live::Coffer { area, actor },
            Route::Quest => Live::Quest { area, actor },
            Route::Encounter => {
                let mut round = Round::for_opponent(Opponent::Area(actor), 100);
                round.outcome = Outcome::Won;
                round.enemy_hp = 0;
                Live::Encounter { area, round }
            }
        }
    }
    fn owned_bag(career: Career) -> Bag {
        let mut bag = Bag::default();
        bag.enable_loadout(career, Journey::Available).unwrap();
        bag
    }

    /// Every chain grants its six pieces one authored step at a time, consumes a
    /// coffer's key, refuses to start with armor, and equips the result through the
    /// ordinary weapon/armor consumers.
    fn walk(chain: Chain) {
        validate_definition().unwrap();
        let career = earned_career(chain.job(), 60);
        let mut bag = owned_bag(career);
        let mut book = Book::default();
        let before = (bag, book);
        let head = step(chain, Piece::Head);
        let head_area = live_area(head);
        assert!(claim(
            career,
            &mut bag,
            &mut book,
            chain,
            Piece::Head,
            evidence(head, &head_area)
        )
        .is_err());
        assert_eq!((bag, book), before);

        for piece in Piece::EVERY {
            let step = step(chain, piece);
            if let Some(key) = step.key {
                assert!(bag.add(key, 1));
            }
            let area = live_area(step);
            assert_eq!(
                claim(
                    career,
                    &mut bag,
                    &mut book,
                    chain,
                    piece,
                    evidence(step, &area)
                )
                .unwrap(),
                Some(step.item)
            );
            assert_eq!(bag.count(step.item), 1);
            assert!(book.claimed(chain, piece));
            assert_eq!(step.key.map_or(0, |key| bag.count(key)), 0);
            // The same route cannot grant the same piece twice.
            assert_eq!(
                claim(
                    career,
                    &mut bag,
                    &mut book,
                    chain,
                    piece,
                    evidence(step, &area)
                )
                .unwrap(),
                None
            );
            assert_eq!(bag.count(step.item), 1);
        }
        assert_eq!(book.count(), PIECES as u32);
        assert_eq!(book.chain_count(chain), PIECES as u32);

        let body = step(chain, Piece::Body);
        assert!(bag.equip_slot(Slot::Body, Some(body.item), career));
        // Worn, it is the original's piece (`crate::artifact_gear`).
        let original = |item| crate::artifact_gear::piece(item).unwrap();
        assert_eq!(bag.loadout.defense(), original(body.item).row.defense);
        let weapon = step(chain, Piece::Weapon);
        assert!(bag.equip(Some(weapon.item), career));
        assert_eq!(
            crate::equipment::definition(weapon.item).map(|w| (w.damage, w.client_delay, w.level)),
            Some((
                original(weapon.item).damage,
                original(weapon.item).delay,
                original(weapon.item).row.level
            ))
        );
        assert_eq!(
            Some(crate::melee_skills::weapon(bag)),
            original(weapon.item).skill
        );
        assert!(crate::weapon_timing::valid_cycle(
            crate::campaign_timing::cycle(career, bag).unwrap()
        ));
        // A chain's armor belongs to its own main job only.
        let other = Job::ALL
            .into_iter()
            .find(|job| *job != chain.job())
            .unwrap();
        assert!(!crate::loadout::allowed(
            earned_career(other, 60),
            Slot::Body,
            body.item
        ));
        bag.validate(Journey::Available).unwrap();
        // The bag record carries stacks and armor slots; the main-hand weapon is a
        // separate saved field, exactly as in the existing save.
        let decoded = Bag::decode(&bag.encode(), Journey::Available).unwrap();
        assert_eq!(decoded.stacks, bag.stacks);
        assert_eq!(decoded.loadout, bag.loadout);
        assert_eq!(Book::decode(&book.encode()).unwrap(), book);
    }

    /// The original artifact quest's route (`claim_by_quest`): the weapon
    /// only, once, under the chain's own gates.
    #[test]
    fn the_quest_route_earns_the_weapon_once_under_the_same_gates() {
        for chain in [Chain::Warrior, Chain::Monk, Chain::RedMage] {
            let weapon = step(chain, Piece::Weapon);
            // On another job: refused, unchanged.
            let career = earned_career(Job::WhiteMage, 75);
            let (mut bag, mut book) = (owned_bag(career), Book::default());
            let before = (bag, book);
            assert!(claim_by_quest(career, &mut bag, &mut book, chain, Piece::Weapon).is_err());
            assert_eq!((bag, book), before);
            let career = earned_career(chain.job(), weapon.level);
            let (mut bag, mut book) = (owned_bag(career), Book::default());
            assert_eq!(
                claim_by_quest(career, &mut bag, &mut book, chain, Piece::Weapon).unwrap(),
                Some(weapon.item)
            );
            assert!(book.claimed(chain, Piece::Weapon) && bag.count(weapon.item) == 1);
            // Once: a second quest claim, or the authored route after it, is a no-op.
            let before = (bag, book);
            assert_eq!(
                claim_by_quest(career, &mut bag, &mut book, chain, Piece::Weapon).unwrap(),
                None
            );
            assert_eq!((bag, book), before);
            // An armor piece by quest: after the weapon, below its own level
            // (its level 50 quest gives level 52 boots), without its
            // coffer's key. The authored route still asks for the level.
            let feet = step(chain, Piece::Feet);
            let career = earned_career(chain.job(), feet.level - 1);
            assert!(
                blocker(career, bag, book, chain, Piece::Feet).is_some_and(|r| r.contains("level"))
            );
            let none = Book::default();
            let mut fresh = owned_bag(career);
            assert!(
                claim_by_quest(career, &mut fresh, &mut none.clone(), chain, Piece::Feet).is_err(),
                "weapon first"
            );
            assert_eq!(
                claim_by_quest(career, &mut bag, &mut book, chain, Piece::Feet).unwrap(),
                Some(feet.item)
            );
            assert!(book.claimed(chain, Piece::Feet) && !book.claimed(chain, Piece::Head));
        }
    }

    #[test]
    fn warrior_chain_is_granted_only_through_its_authored_routes() {
        walk(Chain::Warrior);
    }
    #[test]
    fn monk_chain_is_granted_only_through_its_authored_routes() {
        walk(Chain::Monk);
    }
    #[test]
    fn white_mage_chain_is_granted_only_through_its_authored_routes() {
        walk(Chain::WhiteMage);
    }
    #[test]
    fn black_mage_chain_is_granted_only_through_its_authored_routes() {
        walk(Chain::BlackMage);
    }
    #[test]
    fn red_mage_chain_is_granted_only_through_its_authored_routes() {
        walk(Chain::RedMage);
    }
    #[test]
    fn thief_chain_is_granted_only_through_its_authored_routes() {
        walk(Chain::Thief);
    }

    #[test]
    fn every_unearned_or_wrong_route_claim_is_refused_and_changes_nothing() {
        let warrior = earned_career(Job::Warrior, 60);
        let mut bag = owned_bag(warrior);
        let mut book = Book::default();
        let weapon = step(Chain::Warrior, Piece::Weapon);
        let weapon_area = live_area(weapon);

        // Another job's chain, an under-level career and a coffer without its key.
        let thief = earned_career(Job::Thief, 60);
        assert!(claim(
            thief,
            &mut bag,
            &mut book,
            Chain::Warrior,
            Piece::Weapon,
            evidence(weapon, &weapon_area)
        )
        .is_err());
        let low = earned_career(Job::Warrior, 49);
        let mut low_bag = owned_bag(low);
        assert!(claim(
            low,
            &mut low_bag,
            &mut book,
            Chain::Warrior,
            Piece::Weapon,
            evidence(weapon, &weapon_area)
        )
        .is_err());
        let head = step(Chain::Warrior, Piece::Head);
        let head_area = live_area(head);
        let before = (bag, book);
        assert!(claim(
            warrior,
            &mut bag,
            &mut book,
            Chain::Warrior,
            Piece::Head,
            evidence(head, &head_area)
        )
        .is_err());
        assert_eq!((bag, book), before);

        // A coffer still needs its own owned key: with the chain's weapon already
        // earned, the head piece is refused until its key is carried.
        let mut keyed = bag;
        let mut earned = book;
        assert!(claim(
            warrior,
            &mut keyed,
            &mut earned,
            Chain::Warrior,
            Piece::Weapon,
            evidence(weapon, &weapon_area)
        )
        .unwrap()
        .is_some());
        assert_eq!(
            claim(
                warrior,
                &mut keyed,
                &mut earned,
                Chain::Warrior,
                Piece::Head,
                evidence(head, &head_area)
            )
            .unwrap_err(),
            "The authored chest key is not owned"
        );

        // Wrong role, wrong own name and another route's evidence all refuse.
        assert_eq!(
            live_blocker(
                head,
                evidence(
                    head,
                    &live_area_in(area_ordinal(head), &head.source, Role::Hostile)
                )
            ),
            Some("The authored source holds the wrong role in this area")
        );
        assert_eq!(
            live_blocker(
                head,
                evidence(
                    head,
                    &live_area_in(area_ordinal(head), "Chest", Role::Interactable)
                )
            ),
            Some("This area does not hold the authored source")
        );
        assert_eq!(
            live_blocker(head, evidence(weapon, &weapon_area)),
            Some("This piece is not earned at that route")
        );
        // The authored area is enforced: the right actor in the wrong area is
        // refused, and the refusal changes nothing.
        let elsewhere = live_area_in(140, &head.source, head.route.role());
        assert_eq!(
            live_blocker(head, evidence(head, &elsewhere)),
            Some("This piece is not earned in this area")
        );
        let before = (bag, book);
        assert!(claim(
            warrior,
            &mut bag,
            &mut book,
            Chain::Warrior,
            Piece::Head,
            evidence(head, &elsewhere)
        )
        .is_err());
        assert_eq!((bag, book), before);
        // A lost encounter round is not evidence.
        let body = step(Chain::Warrior, Piece::Body);
        let body_area = live_area(body);
        let actor = body_area.actors()[0].id;
        let mut lost = Round::for_opponent(Opponent::Area(actor), 100);
        lost.outcome = Outcome::Lost;
        assert_eq!(
            live_blocker(
                body,
                Live::Encounter {
                    area: &body_area,
                    round: lost
                }
            ),
            Some("The authored encounter is not won")
        );

        // An owned piece is never granted twice, and the record alone is no grant.
        assert!(bag.add(weapon.item, 1));
        let before = (bag, book);
        assert!(claim(
            warrior,
            &mut bag,
            &mut book,
            Chain::Warrior,
            Piece::Weapon,
            evidence(weapon, &weapon_area)
        )
        .is_err());
        assert_eq!((bag, book), before);
        assert_eq!(Book::default().count(), 0);
    }

    #[test]
    fn earned_state_round_trips_through_the_record() {
        let career = earned_career(Job::Warrior, 60);
        let mut bag = owned_bag(career);
        let mut book = Book::default();
        let weapon = step(Chain::Warrior, Piece::Weapon);
        let area = live_area(weapon);
        assert!(claim(
            career,
            &mut bag,
            &mut book,
            Chain::Warrior,
            Piece::Weapon,
            evidence(weapon, &area)
        )
        .unwrap()
        .is_some());
        let bytes = book.encode();
        assert_eq!(Book::decode(&bytes).unwrap(), book);
        assert_eq!(Book::decode(&[0; RECORD_SIZE]).unwrap(), Book::default());
        for at in [0, 4, 8, RECORD_SIZE - 1] {
            let mut bad = bytes;
            bad[at] ^= 1;
            assert!(Book::decode(&bad).is_err(), "offset{at}");
        }
        // A claim outside the closed mask is not a state this content can produce.
        let mut outside = bytes;
        outside[20] |= 0x10;
        assert!(Book::decode(&outside).is_err());
        // Clearing the only claim is a legal, canonical empty record.
        let mut cleared = bytes;
        cleared[16] ^= 1;
        assert_eq!(Book::decode(&cleared).unwrap(), Book::default());
        assert_ne!(identity(), crate::merits::identity());
    }

    #[test]
    fn definition_is_strict_and_matches_the_authored_policy() {
        validate_definition().unwrap();
        assert_eq!(tables().len(), STEPS);
        for chain in Chain::EVERY {
            assert_eq!(chain_steps(chain).count(), PIECES);
            for piece in Piece::EVERY {
                let step = step(chain, piece);
                assert_eq!(
                    crate::artifact_gear::former_id(step.item),
                    item_id(chain, piece)
                );
                assert_eq!(step.route, route_for(piece));
                assert_eq!(step.key.is_some(), step.route == Route::Coffer);
                assert_eq!(step.family.is_some(), !piece.is_armor());
                assert_eq!(
                    normalized(&step.reward),
                    normalized(crate::artifact_gear::former_label(step.item))
                );
                assert_eq!(piece.slot(), step.piece.slot());
            }
        }
        let axe = step(Chain::Warrior, Piece::Weapon);
        assert_eq!(
            (axe.level, axe.family, axe.damage, axe.delay),
            (50, Some(Skill::Axe), 46, 288)
        );
        assert_eq!(axe.source, "Endracion");
        assert_eq!(step(Chain::Warrior, Piece::Head).defense, 18);
        assert_eq!(
            step(Chain::Warrior, Piece::Head).key,
            Some(Item::PalboroughChestKey)
        );
        // Every authored route names the owned area ordinal it happens in, and
        // every one of those ordinals is a verified landscape.
        for step in tables() {
            assert!(crate::landscapes::VERIFIED
                .iter()
                .any(|landscape| landscape.area == area_ordinal(step)));
        }
        // No authored row names the fabricated coffer actor this fix removed.
        assert!(tables().iter().all(|step| step.source != "Coffer"));
        for needle in [
            "authored-area-enforced-by-owned-ordinal",
            "real-in-area-sources",
            "owned-keys-1025-1026",
        ] {
            assert!(SOURCE.contains(needle), "missing policy {needle}");
        }
        assert_eq!(
            Chain::EVERY.map(|chain| chain.job()),
            [
                Job::Warrior,
                Job::Monk,
                Job::WhiteMage,
                Job::BlackMage,
                Job::RedMage,
                Job::Thief
            ]
        );
        assert_eq!(armor_catalog().len(), STEPS - CHAINS);
        assert_eq!(weapon_catalog().len(), CHAINS);
        assert!(is_hand_to_hand(Item::BeatCesti));
        assert!(!is_hand_to_hand(Item::RazorAxe));

        let bad = |body: &str| parse_body(&format!("FFXI_ARTIFACT_CHAINS 1\n{body}\n"));
        assert!(bad("").is_err());
        assert!(
            parse_body(&SOURCE.replace("FFXI_ARTIFACT_CHAINS 1", "FFXI_ARTIFACT_CHAINS 2"))
                .is_err()
        );
        let full = SOURCE.lines().skip(1).collect::<Vec<_>>().join("\n");
        let replace =
            |needle: &str, replacement: &str| parse_body(&full.replace(needle, replacement));
        assert!(replace("piece war head 40001", "piece monk head 40001").is_err());
        assert!(replace("40001 52 coffer", "40002 52 coffer").is_err());
        assert!(replace(
            "52 coffer Mythril_Seam Palborough_Mines",
            "52 encounter Mythril_Seam Palborough_Mines"
        )
        .is_err());
        assert!(replace("none axe 0 46 288", "none none 0 46 288").is_err());
        assert!(replace("none 18 0 0", "none 18 5 0").is_err());
        assert!(replace("Fighter's_Mask", "Fighter's_Mail").is_err());
        // A key outside its own authored area, and an area the owned world does
        // not have, both reject.
        assert!(replace("palborough none 18", "giddeus none 18").is_err());
        assert!(replace(
            "Palborough_Mines palborough",
            "Konschtat_Highlands palborough"
        )
        .is_err());
        let duplicated = full.replace(
            "piece mnk main 40006 50 quest Ruillont Ordelles_Caves none handtohand 0 15 40 Temple_Cesti",
            "piece war main 40000 50 quest Ruillont Ordelles_Caves none handtohand 0 15 40 Temple_Cesti",
        );
        assert!(parse_body(&duplicated).is_err());
    }

    /// The real connected world this project plays, from a bundle an earlier test
    /// stage also reads. Absent bundles skip instead of pretending to verify.
    const REAL_WORLD: &str =
        "target/owned-zone-discovery/lightbringer-v26-rankten-world-staging/world-jungle.areas";

    /// The authored routes are proven against real content, not a synthetic
    /// fixture: every authored area is a real catalog area, the decoded definition
    /// carries the authored ordinal and its verified landscape, and every authored
    /// source is an actor of the authored role that really stands in it.
    #[test]
    fn every_authored_route_resolves_in_the_real_connected_world() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let catalog = root.join(REAL_WORLD);
        let Ok(catalog_bytes) = std::fs::read_to_string(&catalog) else {
            eprintln!(
                "SKIP real artifact routes: the connected world {} is absent",
                catalog.display()
            );
            return;
        };
        let catalog_dir = catalog.parent().unwrap().to_path_buf();
        let mut areas: Vec<(String, Definition)> = Vec::new();
        for line in catalog_bytes.lines().skip(1) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            let [name, _, population, ..] = fields[..] else {
                continue;
            };
            if population == "-" {
                continue;
            }
            let path = catalog_dir.join(population);
            let bytes = std::fs::read(&path).expect("read a catalog area");
            let definition = Definition::decode(&bytes).expect("decode a catalog area");
            areas.push((name.to_owned(), definition));
        }
        assert!(
            areas.len() > 40,
            "the connected world catalog carries its areas"
        );
        for step in tables() {
            let Some((name, area)) = areas
                .iter()
                .find(|(name, _)| normalized(name) == normalized(&step.area))
            else {
                panic!("authored area {} is absent from the world", step.area);
            };
            assert_eq!(
                area.binding().area_ordinal,
                area_ordinal(step),
                "{} ordinal",
                step.area
            );
            crate::landscapes::validate(area)
                .unwrap_or_else(|error| panic!("{} landscape: {error}", step.area));
            assert!(
                area.actors().iter().any(|actor| {
                    actor.role == step.route.role()
                        && normalized(&actor.name) == normalized(&step.source)
                }),
                "{} {} is not a {} actor of {}",
                step.chain.key(),
                step.source,
                step.route.key(),
                name
            );
        }
    }
}
