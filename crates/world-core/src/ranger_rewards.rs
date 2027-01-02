//! Ranger's earned artifacts and Group-2 merit ranks. Everything in the dedicated
//! tables is authored offline policy. Old ART1/MRT1 bytes and source identities
//! remain unchanged; this book lives in its own appended RGW1 record.
use crate::{
    area::Role,
    artifact_chains::{Live, Piece, Route},
    inventory::{Bag, Item},
    jobs::{Career, Job},
    loadout::Armor,
    melee_skills::Skill,
    practice::{Opponent, Outcome},
    ranged_gear::{Gear, Kind as RangedKind},
};
use std::sync::OnceLock;

pub const ARTIFACT_SOURCE: &str = include_str!("../content/campaign/ranger-rewards.txt");
pub const MERIT_SOURCE: &str = include_str!("../content/campaign/ranger-merits.txt");
pub const GEAR_SOURCE: &str = include_str!("../content/campaign/ranger-gear.txt");
pub const RECORD_SIZE: usize = 32;
pub const ITEM_BASE: u32 = 40_116;
pub const JOB_MASK: u32 = 1 << Job::Ranger as u8;
pub const MERIT_RANK_CAP: u8 = 5;
pub const MERIT_TOTAL_CAP: u8 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Merit {
    StealthShot = 1,
    FlashyShot = 2,
    Snapshot = 3,
    Recycle = 4,
}
impl Merit {
    pub const ALL: [Self; 4] = [
        Self::StealthShot,
        Self::FlashyShot,
        Self::Snapshot,
        Self::Recycle,
    ];
    pub const EVERY: [Self; 4] = Self::ALL;
    pub fn label(self) -> &'static str {
        match self {
            Self::StealthShot => "Stealth Shot",
            Self::FlashyShot => "Flashy Shot",
            Self::Snapshot => "Snapshot",
            Self::Recycle => "Recycle",
        }
    }
    pub fn decode(value: u8) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|row| *row as u8 == value)
            .ok_or_else(|| "Unknown Ranger merit".into())
    }
    fn index(self) -> usize {
        self as usize - 1
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub piece: Piece,
    pub item: Item,
    pub level: u8,
    pub route: Route,
    pub area: u16,
    pub actor: u32,
    pub source: String,
    pub key: Option<Item>,
    pub family: Option<Skill>,
    pub defense: u16,
    pub damage: u16,
    pub delay: u16,
}

fn normalized(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn parse_artifacts(text: &str) -> Result<Vec<Step>, String> {
    let mut lines = text
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty());
    if lines.next() != Some("FFXI_RANGER_ARTIFACTS 1")
        || lines.next()
            != Some("record RGW1 revision1 fixed32 independent-of-ART1 earned-not-granted")
    {
        return Err("Unknown Ranger artifact source".into());
    }
    let mut rows = Vec::new();
    for line in lines {
        let f: Vec<_> = line.split_whitespace().collect();
        if f.len() != 13 || f[0] != "piece" {
            return Err("Malformed Ranger artifact row".into());
        }
        let piece = Piece::EVERY
            .into_iter()
            .find(|piece| piece.key() == f[1])
            .ok_or("Unknown Ranger artifact piece")?;
        let number = |s: &str| {
            s.parse::<u16>()
                .map_err(|_| "Invalid Ranger artifact number".to_owned())
        };
        let item = Item::decode(f[2].parse().map_err(|_| "Invalid Ranger artifact item")?)?;
        let route = Route::EVERY
            .into_iter()
            .find(|route| route.key() == f[4])
            .ok_or("Unknown Ranger artifact route")?;
        let row = Step {
            piece,
            item,
            level: f[3].parse().map_err(|_| "Invalid Ranger artifact level")?,
            route,
            area: number(f[5])?,
            actor: u32::from_str_radix(
                f[6].strip_prefix("0x")
                    .ok_or("Invalid Ranger source actor")?,
                16,
            )
            .map_err(|_| "Invalid Ranger source actor")?,
            source: f[7].replace('_', " "),
            key: match f[8] {
                "none" => None,
                "palborough" => Some(Item::PalboroughChestKey),
                "giddeus" => Some(Item::GiddeusChestKey),
                _ => return Err("Unknown Ranger coffer key".into()),
            },
            family: match f[9] {
                "none" => None,
                "archery" => Some(Skill::Archery),
                _ => return Err("Unknown Ranger artifact weapon family".into()),
            },
            defense: number(f[10])?,
            damage: number(f[11])?,
            delay: number(f[12])?,
        };
        if crate::artifact_gear::former_id(item) != ITEM_BASE + u32::from(piece as u8 - 1)
            || row.route != crate::artifact_chains::route_for(piece)
            || !(40..=60).contains(&row.level)
            || piece.is_armor() && row.level < 50
            || piece == Piece::Weapon && row.level != 41
            || rows.iter().any(|old: &Step| old.piece == piece)
            || (piece == Piece::Weapon
                && (row.family != Some(Skill::Archery)
                    || row.damage == 0
                    || row.delay == 0
                    || row.defense != 0))
            || (piece.is_armor()
                && (row.family.is_some() || row.damage != 0 || row.delay != 0 || row.defense == 0))
            || (route == Route::Coffer) != row.key.is_some()
        {
            return Err("Inconsistent Ranger artifact row".into());
        }
        rows.push(row);
    }
    rows.sort_by_key(|row| row.piece);
    if rows.len() != Piece::EVERY.len() {
        return Err("Incomplete Ranger artifact chain".into());
    }
    Ok(rows)
}

pub fn tables() -> &'static [Step] {
    static DATA: OnceLock<Vec<Step>> = OnceLock::new();
    DATA.get_or_init(|| parse_artifacts(ARTIFACT_SOURCE).expect("immutable Ranger artifacts"))
}
pub fn step(piece: Piece) -> &'static Step {
    &tables()[piece as usize - 1]
}
pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"ranger-earned-rewards-v1\0".as_slice(),
            ARTIFACT_SOURCE.as_bytes(),
            MERIT_SOURCE.as_bytes(),
            GEAR_SOURCE.as_bytes(),
        ]
        .concat(),
    )
}

pub fn validate_definition() -> Result<(), String> {
    let rows = parse_artifacts(ARTIFACT_SOURCE)?;
    let merit_lines: Vec<_> = MERIT_SOURCE
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .collect();
    if merit_lines.len() != 10
        || merit_lines[0] != "FFXI_RANGER_MERITS 1"
        || merit_lines[1] != "category group2 RNG row-cap5 total-cap10 cost1 level75"
        || merit_lines[2..6]
            != [
                "merit stealthshot Stealth_Shot",
                "merit flashyshot Flashy_Shot",
                "merit snapshot Snapshot",
                "merit recycle Recycle",
            ]
        || merit_lines[6..10]
            != [
                "policy stealthshot rank1-unlocks next-paid-shot-enmity-minus20percent-per-rank recast300s-minus60s-per-extra-rank",
                "policy flashyshot rank1-unlocks next-paid-shot-ignore-positive-level-correction enmity150percent recast1200s-minus150s-per-extra-rank",
                "policy snapshot earned-main-RNG75 aim-minus2percent-per-rank",
                "policy recycle earned-main-RNG75 paid-ammo-retain5percent-per-rank saved-SKL1-roll",
            ]
    {
        return Err("Unknown Ranger merit definition".into());
    }
    let gear_lines: Vec<_> = GEAR_SOURCE
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .collect();
    if gear_lines.len() != 8
        || gear_lines[0] != "FFXI_RANGER_GEAR 1"
        || gear_lines[1]
            != "policy items40116-40121 rng-only-mask00000800 no-resale no-hidden-effects"
    {
        return Err("Unknown Ranger gear definition".into());
    }
    for (row, line) in rows.iter().zip(&gear_lines[2..]) {
        let expected = if row.piece == Piece::Weapon {
            format!(
                "ranged {} {} {JOB_MASK:08x} {} {} Bow 0",
                crate::artifact_gear::former_id(row.item),
                row.level,
                row.damage,
                row.delay
            )
        } else {
            format!(
                "armor {} {} {:04x} {JOB_MASK:08x} {}",
                crate::artifact_gear::former_id(row.item),
                row.level,
                1u16 << row.piece.slot() as u8,
                row.defense
            )
        };
        if *line != expected {
            return Err("Ranger artifact and gear definitions disagree".into());
        }
    }
    Ok(())
}

// Independent observed source placements; this is not derived from the rows it
// validates. These actors are retained in the existing v63 population cache.
const PLACEMENTS: [(Piece, u16, u32, &str, Role); 6] = [
    (
        Piece::Weapon,
        230,
        0x010e6061,
        "Endracion",
        Role::Interactable,
    ),
    (
        Piece::Head,
        143,
        0x0108f190,
        "Mythril Seam",
        Role::Interactable,
    ),
    (Piece::Body, 161, 0x010a1014, "Demon Knight", Role::Hostile),
    (
        Piece::Hands,
        143,
        0x0108f199,
        "Refiner Lid",
        Role::Interactable,
    ),
    (Piece::Legs, 195, 0x010c3059, "Lich", Role::Hostile),
    (
        Piece::Feet,
        145,
        0x010911c7,
        "Uu Zhoumo",
        Role::Interactable,
    ),
];
pub fn validate_runtime() -> Result<(), String> {
    validate_definition()?;
    for row in tables() {
        let (_, area, actor, name, role) = PLACEMENTS
            .iter()
            .find(|entry| entry.0 == row.piece)
            .ok_or("Missing Ranger artifact source")?;
        if row.area != *area
            || row.actor != *actor
            || normalized(&row.source) != normalized(name)
            || row.route.role() != *role
            || !crate::landscapes::VERIFIED
                .iter()
                .any(|entry| entry.area == row.area)
            || row.key.is_some_and(|key| {
                (key == Item::PalboroughChestKey && row.area != 143)
                    || (key == Item::GiddeusChestKey && row.area != 145)
            })
        {
            return Err("Ranger artifact source is not independently placed".into());
        }
    }
    Ok(())
}
pub fn available(job: Job) -> bool {
    job == Job::Ranger && validate_runtime().is_ok()
}

/// The artifact weapon occupies Range, never Main. Native bow/arrow
/// compatibility remains the ordinary closed ranged-gear compatibility path.
pub fn ranged_catalog() -> &'static [Gear] {
    static DATA: OnceLock<Vec<Gear>> = OnceLock::new();
    DATA.get_or_init(|| {
        tables()
            .iter()
            .filter(|row| row.piece == Piece::Weapon)
            .map(|row| Gear {
                item: row.item,
                level: row.level,
                jobs: JOB_MASK,
                damage: row.damage,
                delay: row.delay,
                stack: 1,
                kind: RangedKind::Bow,
                buy: 0,
            })
            .map(crate::artifact_gear::bow)
            .collect()
    })
}
pub fn ranged_definition(item: Item) -> Option<&'static Gear> {
    ranged_catalog().iter().find(|row| row.item == item)
}
pub fn armor_catalog() -> &'static [Armor] {
    static DATA: OnceLock<Vec<Armor>> = OnceLock::new();
    DATA.get_or_init(|| {
        tables()
            .iter()
            .filter(|row| row.piece.is_armor())
            .map(|row| Armor {
                item: row.item,
                revision: 1,
                key: format!("gear.artifact.rng.{}", row.piece.key()),
                level: row.level,
                slots: 1 << row.piece.slot() as u8,
                jobs: JOB_MASK,
                defense: row.defense,
                modifiers: [0; 7],
                buy: 0,
                sell: 0,
            })
            .map(crate::artifact_gear::armor)
            .collect()
    })
}
pub fn armor_definition(item: Item) -> Option<&'static Armor> {
    armor_catalog().iter().find(|row| row.item == item)
}
pub fn family(item: Item) -> Option<Skill> {
    tables()
        .iter()
        .find(|row| row.item == item)
        .and_then(|row| row.family)
}

/// Used by append-only envelope selection, including gear transferred to storage.
pub fn owned(bag: Bag, storage: crate::storage::Storage) -> bool {
    tables()
        .iter()
        .any(|row| bag.count(row.item) != 0 || storage.count(row.item) != 0)
}

pub fn blocker(career: Career, bag: Bag, book: Book, piece: Piece) -> Option<&'static str> {
    let row = step(piece);
    if book.claimed(piece) {
        return Some("This Ranger artifact is already earned");
    }
    if !crate::campaign::nation_play(career.campaign())
        || career.main() != Some(Job::Ranger)
        || !career.equipment_enabled()
    {
        return Some("Ranger artifacts require their own campaign main job");
    }
    if crate::melee_skills::career_level(career) < row.level {
        return Some("Main job level is below this Ranger artifact");
    }
    if !bag.expanded() {
        return Some("Ranger artifacts require the expanded campaign inventory");
    }
    if piece.is_armor() && !book.claimed(Piece::Weapon) {
        return Some("Earn the Ranger artifact bow first");
    }
    if bag.count(row.item) != 0 {
        return Some("This Ranger artifact is already owned");
    }
    if row.key.is_some_and(|key| bag.count(key) == 0) {
        return Some("Bring the authored coffer's chest key");
    }
    None
}
pub fn live_blocker(row: &Step, live: Live<'_>) -> Option<&'static str> {
    if live.route() != row.route {
        return Some("This Ranger artifact requires a different route");
    }
    let (area, actor) = match live {
        Live::Coffer { area, actor } | Live::Quest { area, actor } => (area, actor),
        Live::Encounter { area, round } => match round.opponent {
            Opponent::Area(actor) if round.outcome == Outcome::Won && round.enemy_hp == 0 => {
                (area, actor)
            }
            _ => return Some("Win the authored Ranger artifact encounter first"),
        },
    };
    if crate::landscapes::validate(area).is_err() || area.binding().area_ordinal != row.area {
        return Some("This is not the Ranger artifact's verified area");
    }
    match area.actor(actor) {
        Some(source)
            if source.id == row.actor
                && source.role == row.route.role()
                && normalized(&source.name) == normalized(&row.source) =>
        {
            None
        }
        _ => Some("The authored Ranger artifact source is absent"),
    }
}
pub fn claim(
    career: Career,
    bag: &mut Bag,
    book: &mut Book,
    piece: Piece,
    live: Live<'_>,
) -> Result<Option<Item>, String> {
    validate_runtime()?;
    if book.claimed(piece) {
        return Ok(None);
    }
    if let Some(reason) =
        blocker(career, *bag, *book, piece).or_else(|| live_blocker(step(piece), live))
    {
        return Err(reason.into());
    }
    let mut next_bag = *bag;
    if step(piece).key.is_some_and(|key| !next_bag.remove(key, 1)) {
        return Err("Bring the authored coffer's chest key".into());
    }
    if !next_bag.add(step(piece).item, 1) {
        return Err("No inventory space for this Ranger artifact".into());
    }
    let mut next_book = *book;
    next_book.claimed |= 1 << (piece as u8 - 1);
    next_book.validate()?;
    *bag = next_bag;
    *book = next_book;
    Ok(Some(step(piece).item))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    claimed: u8,
    ranks: [u8; 4],
}
pub type Book = State;
impl State {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn claimed(self, piece: Piece) -> bool {
        self.claimed & (1 << (piece as u8 - 1)) != 0
    }
    /// Marks `piece` earned by its original quest (`crate::quest_log`, an
    /// `artifact` row): the one other way a piece is earned. `false` when
    /// it already is, or when the weapon is not earned first.
    pub fn earn_by_quest(&mut self, piece: Piece) -> bool {
        if self.claimed(piece) || piece != Piece::Weapon && !self.claimed(Piece::Weapon) {
            return false;
        }
        self.claimed |= 1 << (piece as u8 - 1);
        true
    }
    pub fn count(self) -> u32 {
        self.claimed.count_ones()
    }
    pub fn next(self) -> Option<&'static Step> {
        Piece::EVERY
            .into_iter()
            .find(|piece| !self.claimed(*piece))
            .map(step)
    }
    pub fn rank(self, row: Merit) -> u8 {
        self.ranks[row.index()]
    }
    /// re794: the retail merit ranks drive this row once retail merits are
    /// active (`authority::retail_merit_actions::project`).
    pub fn set_merit_rank(&mut self, row: Merit, rank: u8) {
        self.ranks[row.index()] = rank.min(5);
    }
    pub fn spent(self) -> u8 {
        self.ranks.iter().sum()
    }
    pub fn merits(self) -> crate::ranger::Merits {
        crate::ranger::Merits {
            stealth_shot: self.rank(Merit::StealthShot),
            flashy_shot: self.rank(Merit::FlashyShot),
            snapshot: self.rank(Merit::Snapshot),
            recycle: self.rank(Merit::Recycle),
        }
    }
    pub fn validate(self) -> Result<(), String> {
        if self.claimed & !0x3f != 0
            || (self.claimed & !1 != 0 && !self.claimed(Piece::Weapon))
            || self.ranks.iter().any(|rank| *rank > MERIT_RANK_CAP)
            || self.spent() > MERIT_TOTAL_CAP
        {
            return Err("Invalid Ranger reward state; preserve save".into());
        }
        Ok(())
    }
    pub fn spend(
        &mut self,
        career: Career,
        pool: &mut crate::merits::Book,
        row: Merit,
    ) -> Result<bool, String> {
        self.validate()?;
        if career.main() != Some(Job::Ranger)
            || crate::melee_skills::career_level(career) < crate::merits::LEVEL
        {
            return Err("Ranger merits require an earned level 75 main Ranger".into());
        }
        if self.rank(row) >= MERIT_RANK_CAP || self.spent() >= MERIT_TOTAL_CAP {
            return Err("Ranger Group-2 merit category is full".into());
        }
        let mut next_pool = *pool;
        next_pool.spend_point()?;
        let mut next = *self;
        next.ranks[row.index()] += 1;
        next.validate()?;
        *pool = next_pool;
        *self = next;
        Ok(true)
    }
    pub fn respec(
        &mut self,
        career: Career,
        pool: &mut crate::merits::Book,
    ) -> Result<u32, String> {
        self.validate()?;
        if career.main() != Some(Job::Ranger)
            || crate::melee_skills::career_level(career) < crate::merits::LEVEL
        {
            return Err("Ranger merits require an earned level 75 main Ranger".into());
        }
        let mut next_pool = *pool;
        let count = u32::from(self.spent());
        next_pool.refund_points(count)?;
        *pool = next_pool;
        self.ranks = [0; 4];
        Ok(count)
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(b"RGW1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16] = self.claimed;
        b[17..21].copy_from_slice(&self.ranks);
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown Ranger reward extent".into());
        }
        if b.iter().all(|byte| *byte == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"RGW1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
        {
            return Err("Unknown Ranger reward revision/source; preserve save".into());
        }
        let value = Self {
            claimed: b[16],
            ranks: b[17..21].try_into().unwrap(),
        };
        value.validate()?;
        if value.encode() != b {
            return Err("Noncanonical Ranger reward record".into());
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        area::{Actor, Binding, Definition},
        campaign::Campaign,
        journey::Journey,
        practice::Round,
    };
    use glam::Vec3;

    fn career(job: Job, level: u8) -> Career {
        let mut c = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
        let rules = crate::job_content::rules_for(c).unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(15)
                .unwrap(),
            rules,
        )
        .unwrap();
        for unlock in [
            Career::unlock_first_limit_break,
            Career::unlock_mountains,
            Career::unlock_crests,
            Career::unlock_clouds,
            Career::unlock_stars,
        ] {
            unlock(&mut c).unwrap();
        }
        let rules = crate::job_content::rules_for(c).unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap()
                .saturating_sub(c.xp_of(job)),
            rules,
        )
        .unwrap();
        c
    }
    fn bag(c: Career) -> Bag {
        let mut b = Bag::default();
        b.enable_loadout(c, Journey::Available).unwrap();
        b
    }
    fn area(row: &Step) -> Definition {
        Definition::new_with_spawn(
            Binding {
                scene: crate::landscapes::VERIFIED
                    .iter()
                    .find(|entry| entry.area == row.area)
                    .unwrap()
                    .scene,
                area_ordinal: row.area,
                entity_slot: 21,
                entity_source: 31,
                area_source: 41,
            },
            vec![Actor {
                id: row.actor,
                source_row: 1,
                name: row.source.clone(),
                home: Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: row.route.role(),
            }],
            Vec3::ZERO,
        )
        .unwrap()
    }
    fn evidence<'a>(row: &Step, area: &'a Definition) -> Live<'a> {
        match row.route {
            Route::Quest => Live::Quest {
                area,
                actor: row.actor,
            },
            Route::Coffer => Live::Coffer {
                area,
                actor: row.actor,
            },
            Route::Encounter => {
                let mut round = Round::for_opponent(Opponent::Area(row.actor), 100);
                round.outcome = Outcome::Won;
                round.enemy_hp = 0;
                Live::Encounter { area, round }
            }
        }
    }
    #[test]
    fn ranger_artifacts_require_sources_keys_main_job_and_once_only_rewards() {
        validate_runtime().unwrap();
        let c = career(Job::Ranger, 60);
        let mut b = bag(c);
        let mut book = Book::default();
        let head = step(Piece::Head);
        let a = area(head);
        let before = (b, book);
        assert!(claim(c, &mut b, &mut book, Piece::Head, evidence(head, &a)).is_err());
        assert_eq!((b, book), before);
        for piece in Piece::EVERY {
            let row = step(piece);
            let a = area(row);
            if let Some(key) = row.key {
                assert!(b.add(key, 1));
            }
            assert_eq!(
                claim(c, &mut b, &mut book, piece, evidence(row, &a)).unwrap(),
                Some(row.item)
            );
            assert_eq!(
                claim(c, &mut b, &mut book, piece, evidence(row, &a)).unwrap(),
                None
            );
            assert_eq!(b.count(row.item), 1);
            assert!(row.key.is_none_or(|key| b.count(key) == 0));
            book = Book::decode(&book.encode()).unwrap();
        }
        assert_eq!(book.count(), 6);
        assert!(book.next().is_none());
        assert_eq!(ranged_catalog()[0].jobs, JOB_MASK);
        assert!(armor_catalog().iter().all(|row| row.jobs == JOB_MASK));
        assert!(!b.equip(Some(step(Piece::Weapon).item), c));
        assert!(b.equip_slot(
            crate::loadout::Slot::Range,
            Some(step(Piece::Weapon).item),
            c
        ));
        assert_eq!(
            b.equipped(crate::loadout::Slot::Range),
            Some(step(Piece::Weapon).item)
        );
        assert_eq!(
            crate::ranged_gear::definition(step(Piece::Weapon).item)
                .unwrap()
                .kind,
            RangedKind::Bow
        );
        assert!(b.equip_slot(crate::loadout::Slot::Body, Some(step(Piece::Body).item), c));
        // Worn, it is the original's piece (`crate::artifact_gear`).
        assert_eq!(
            b.loadout.defense(),
            crate::artifact_gear::row(step(Piece::Body).item)
                .unwrap()
                .defense
        );
        let sword = step(Piece::Weapon);
        let a = area(sword);
        let mut other = bag(career(Job::Warrior, 60));
        let mut empty = Book::default();
        assert!(claim(
            career(Job::Warrior, 60),
            &mut other,
            &mut empty,
            Piece::Weapon,
            evidence(sword, &a)
        )
        .is_err());
    }
    #[test]
    fn ranger_artifact_wrong_area_actor_loss_and_full_bag_are_atomic() {
        let c = career(Job::Ranger, 60);
        let mut b = bag(c);
        let mut book = Book::default();
        let sword = step(Piece::Weapon);
        let a = area(sword);
        assert!(live_blocker(
            sword,
            Live::Quest {
                area: &a,
                actor: 0x010e6000
            }
        )
        .is_some());
        claim(c, &mut b, &mut book, Piece::Weapon, evidence(sword, &a)).unwrap();
        let body = step(Piece::Body);
        let a = area(body);
        let round = Round::for_opponent(Opponent::Area(body.actor), 100);
        let before = (b, book);
        assert!(claim(
            c,
            &mut b,
            &mut book,
            Piece::Body,
            Live::Encounter { area: &a, round }
        )
        .is_err());
        assert_eq!((b, book), before);
        let head = step(Piece::Head);
        let a = area(head);
        assert!(b.add(Item::PalboroughChestKey, 1));
        for id in 0..=40_121 {
            let Ok(row) = Item::decode(id) else { continue };
            if b.full() {
                break;
            }
            if row != head.item {
                b.add(row, 1);
            }
        }
        assert_eq!(b.used(), b.capacity(), "the fixture is actually full");
        // Spending the one key held makes the room.
        assert_eq!(
            claim(c, &mut b, &mut book, Piece::Head, evidence(head, &a)).unwrap(),
            Some(head.item)
        );
        assert_eq!(b.count(Item::PalboroughChestKey), 0);
        assert_eq!(b.used(), b.capacity());
        // The encounter route consumes no item and therefore has no free slot.
        let body = step(Piece::Body);
        let a = area(body);
        let before = (b, book);
        assert!(claim(c, &mut b, &mut book, Piece::Body, evidence(body, &a)).is_err());
        assert_eq!((b, book), before);
    }
    #[test]
    fn ranger_merits_spend_real_points_cap_refund_and_preserve_artifacts() {
        let c = career(Job::Ranger, 75);
        let mut pool = crate::merits::Book::default();
        let mut book = Book {
            claimed: 1,
            ..Book::default()
        };
        assert!(book.spend(c, &mut pool, Merit::StealthShot).is_err());
        pool.earn(200_000);
        assert!(book
            .spend(career(Job::Ranger, 74), &mut pool, Merit::StealthShot)
            .is_err());
        assert!(book
            .spend(career(Job::Warrior, 75), &mut pool, Merit::StealthShot)
            .is_err());
        for _ in 0..5 {
            book.spend(c, &mut pool, Merit::StealthShot).unwrap();
        }
        let before = (book, pool);
        assert!(book.spend(c, &mut pool, Merit::StealthShot).is_err());
        assert_eq!((book, pool), before);
        for _ in 0..5 {
            book.spend(c, &mut pool, Merit::FlashyShot).unwrap();
        }
        let before = (book, pool);
        assert!(book.spend(c, &mut pool, Merit::Recycle).is_err());
        assert_eq!((book, pool), before);
        assert_eq!(pool.points(), 10);
        assert_eq!(book.merits().stealth_shot, 5);
        assert_eq!(Book::decode(&book.encode()).unwrap(), book);
        assert_eq!(book.respec(c, &mut pool).unwrap(), 10);
        assert_eq!(pool.points(), 20);
        assert_eq!(book.count(), 1);
        assert_eq!(book.spent(), 0);
        assert_eq!(book.respec(c, &mut pool).unwrap(), 0);
        assert_eq!(pool.points(), 20);
    }
    #[test]
    fn ranger_reward_codec_rejects_forgery_and_keeps_old_books_empty() {
        assert_eq!(Book::decode(&[0; RECORD_SIZE]).unwrap(), Book::default());
        for (offset, value) in [(16, 0x80), (16, 2), (17, 6), (21, 1), (4, 2), (8, 0)] {
            let mut bytes = Book::default().encode();
            bytes[offset] = value;
            assert!(Book::decode(&bytes).is_err(), "offset {offset}");
        }
        let mut bytes = Book::default().encode();
        bytes[17..21].copy_from_slice(&[5, 5, 1, 0]);
        assert!(Book::decode(&bytes).is_err());
    }
}
