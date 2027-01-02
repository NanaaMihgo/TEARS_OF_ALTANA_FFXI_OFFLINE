//! Samurai's earned artifacts and Group-2 merit ranks. Everything in the dedicated
//! tables is authored offline policy. Old ART1/MRT1 bytes and source identities
//! remain unchanged; this book lives in its own appended SMW1 record.
use crate::{
    area::Role,
    artifact_chains::{Live, Piece, Route},
    equipment::Weapon,
    inventory::{Bag, Item},
    jobs::{Career, Job},
    loadout::Armor,
    melee_skills::Skill,
    practice::{Opponent, Outcome},
};
use std::sync::OnceLock;

pub const ARTIFACT_SOURCE: &str = include_str!("../content/campaign/samurai-rewards.txt");
pub const MERIT_SOURCE: &str = include_str!("../content/campaign/samurai-merits.txt");
pub const GEAR_SOURCE: &str = include_str!("../content/campaign/samurai-gear.txt");
pub const RECORD_SIZE: usize = 32;
pub const ITEM_BASE: u32 = 40_122;
pub const JOB_MASK: u32 = 1 << Job::Samurai as u8;
pub const MERIT_RANK_CAP: u8 = 5;
pub const MERIT_TOTAL_CAP: u8 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Merit {
    Shikikoyo = 1,
    BladeBash = 2,
    Ikishoten = 3,
    Overwhelm = 4,
}
impl Merit {
    pub const ALL: [Self; 4] = [
        Self::Shikikoyo,
        Self::BladeBash,
        Self::Ikishoten,
        Self::Overwhelm,
    ];
    pub const EVERY: [Self; 4] = Self::ALL;
    pub fn label(self) -> &'static str {
        match self {
            Self::Shikikoyo => "Shikikoyo",
            Self::BladeBash => "Blade Bash",
            Self::Ikishoten => "Ikishoten",
            Self::Overwhelm => "Overwhelm",
        }
    }
    pub fn decode(value: u8) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|row| *row as u8 == value)
            .ok_or_else(|| "Unknown Samurai merit".into())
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
    if lines.next() != Some("FFXI_SAMURAI_ARTIFACTS 1")
        || lines.next()
            != Some("record SMW1 revision1 fixed32 independent-of-ART1 earned-not-granted")
    {
        return Err("Unknown Samurai artifact source".into());
    }
    let mut rows = Vec::new();
    for line in lines {
        let f: Vec<_> = line.split_whitespace().collect();
        if f.len() != 13 || f[0] != "piece" {
            return Err("Malformed Samurai artifact row".into());
        }
        let piece = Piece::EVERY
            .into_iter()
            .find(|piece| piece.key() == f[1])
            .ok_or("Unknown Samurai artifact piece")?;
        let number = |s: &str| {
            s.parse::<u16>()
                .map_err(|_| "Invalid Samurai artifact number".to_owned())
        };
        let item = Item::decode(f[2].parse().map_err(|_| "Invalid Samurai artifact item")?)?;
        let route = Route::EVERY
            .into_iter()
            .find(|route| route.key() == f[4])
            .ok_or("Unknown Samurai artifact route")?;
        let row = Step {
            piece,
            item,
            level: f[3].parse().map_err(|_| "Invalid Samurai artifact level")?,
            route,
            area: number(f[5])?,
            actor: u32::from_str_radix(
                f[6].strip_prefix("0x")
                    .ok_or("Invalid Samurai source actor")?,
                16,
            )
            .map_err(|_| "Invalid Samurai source actor")?,
            source: f[7].replace('_', " "),
            key: match f[8] {
                "none" => None,
                "palborough" => Some(Item::PalboroughChestKey),
                "giddeus" => Some(Item::GiddeusChestKey),
                _ => return Err("Unknown Samurai coffer key".into()),
            },
            family: match f[9] {
                "none" => None,
                "greatkatana" => Some(Skill::GreatKatana),
                _ => return Err("Unknown Samurai artifact weapon family".into()),
            },
            defense: number(f[10])?,
            damage: number(f[11])?,
            delay: number(f[12])?,
        };
        if crate::artifact_gear::former_id(item) != ITEM_BASE + u32::from(piece as u8 - 1)
            || row.route != crate::artifact_chains::route_for(piece)
            || !(40..=60).contains(&row.level)
            || piece.is_armor() && row.level < 50
            || piece == Piece::Weapon && row.level != 42
            || rows.iter().any(|old: &Step| old.piece == piece)
            || (piece == Piece::Weapon
                && (row.family != Some(Skill::GreatKatana)
                    || row.damage == 0
                    || row.delay == 0
                    || row.defense != 0))
            || (piece.is_armor()
                && (row.family.is_some() || row.damage != 0 || row.delay != 0 || row.defense == 0))
            || (route == Route::Coffer) != row.key.is_some()
        {
            return Err("Inconsistent Samurai artifact row".into());
        }
        rows.push(row);
    }
    rows.sort_by_key(|row| row.piece);
    if rows.len() != Piece::EVERY.len() {
        return Err("Incomplete Samurai artifact chain".into());
    }
    Ok(rows)
}

pub fn tables() -> &'static [Step] {
    static DATA: OnceLock<Vec<Step>> = OnceLock::new();
    DATA.get_or_init(|| parse_artifacts(ARTIFACT_SOURCE).expect("immutable Samurai artifacts"))
}
pub fn step(piece: Piece) -> &'static Step {
    &tables()[piece as usize - 1]
}
pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"samurai-earned-rewards-v1\0".as_slice(),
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
        || merit_lines[0] != "FFXI_SAMURAI_MERITS 1"
        || merit_lines[1] != "category group2 SAM row-cap5 total-cap10 cost1 level75"
        || merit_lines[2..6]
            != [
                "merit shikikoyo Shikikoyo",
                "merit bladebash Blade_Bash",
                "merit ikishoten Ikishoten",
                "merit overwhelm Overwhelm",
            ]
        || merit_lines[6..10]
            != [
                "policy shikikoyo rank1-unlocks actual-TP-transfer-to-live-party-member",
                "policy bladebash rank1-unlocks paid-physical-bash-and-stun",
                "policy ikishoten earned-main-SAM75 actual-Zanshin-hit-TP-only",
                "policy overwhelm earned-main-SAM75 frontal-melee-weapon-skill-only",
            ]
    {
        return Err("Unknown Samurai merit definition".into());
    }
    let gear_lines: Vec<_> = GEAR_SOURCE
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .collect();
    if gear_lines.len() != 8
        || gear_lines[0] != "FFXI_SAMURAI_GEAR 1"
        || gear_lines[1]
            != "policy items40122-40127 sam-only-mask00001000 no-resale no-hidden-effects"
    {
        return Err("Unknown Samurai gear definition".into());
    }
    for (row, line) in rows.iter().zip(&gear_lines[2..]) {
        let expected = if row.piece == Piece::Weapon {
            format!(
                "weapon {} {} {JOB_MASK:08x} {} {}",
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
            return Err("Samurai artifact and gear definitions disagree".into());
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
    (Piece::Body, 162, 0x010a2007, "Demon Knight", Role::Hostile),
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
            .ok_or("Missing Samurai artifact source")?;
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
            return Err("Samurai artifact source is not independently placed".into());
        }
    }
    Ok(())
}
pub fn available(job: Job) -> bool {
    job == Job::Samurai && validate_runtime().is_ok()
}

pub fn weapon_catalog() -> &'static [Weapon] {
    static DATA: OnceLock<Vec<Weapon>> = OnceLock::new();
    DATA.get_or_init(|| {
        tables()
            .iter()
            .filter(|row| row.piece == Piece::Weapon)
            .map(|row| Weapon {
                item: row.item,
                level: row.level,
                jobs: JOB_MASK,
                damage: row.damage,
                client_delay: row.delay,
            })
            .map(crate::artifact_gear::weapon)
            .collect()
    })
}
pub fn weapon_definition(item: Item) -> Option<&'static Weapon> {
    weapon_catalog().iter().find(|row| row.item == item)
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
                key: format!("gear.artifact.sam.{}", row.piece.key()),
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
        return Some("This Samurai artifact is already earned");
    }
    if !crate::campaign::nation_play(career.campaign())
        || career.main() != Some(Job::Samurai)
        || !career.equipment_enabled()
    {
        return Some("Samurai artifacts require their own campaign main job");
    }
    if crate::melee_skills::career_level(career) < row.level {
        return Some("Main job level is below this Samurai artifact");
    }
    if !bag.expanded() {
        return Some("Samurai artifacts require the expanded campaign inventory");
    }
    if piece.is_armor() && !book.claimed(Piece::Weapon) {
        return Some("Earn the Samurai artifact greatkatana first");
    }
    if bag.count(row.item) != 0 {
        return Some("This Samurai artifact is already owned");
    }
    if row.key.is_some_and(|key| bag.count(key) == 0) {
        return Some("Bring the authored coffer's chest key");
    }
    None
}
pub fn live_blocker(row: &Step, live: Live<'_>) -> Option<&'static str> {
    if live.route() != row.route {
        return Some("This Samurai artifact requires a different route");
    }
    let (area, actor) = match live {
        Live::Coffer { area, actor } | Live::Quest { area, actor } => (area, actor),
        Live::Encounter { area, round } => match round.opponent {
            Opponent::Area(actor) if round.outcome == Outcome::Won && round.enemy_hp == 0 => {
                (area, actor)
            }
            _ => return Some("Win the authored Samurai artifact encounter first"),
        },
    };
    if crate::landscapes::validate(area).is_err() || area.binding().area_ordinal != row.area {
        return Some("This is not the Samurai artifact's verified area");
    }
    match area.actor(actor) {
        Some(source)
            if source.id == row.actor
                && source.role == row.route.role()
                && normalized(&source.name) == normalized(&row.source) =>
        {
            None
        }
        _ => Some("The authored Samurai artifact source is absent"),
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
        return Err("No inventory space for this Samurai artifact".into());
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
    quested: bool,
}
pub type Book = State;
impl State {
    pub fn quested_weapon_skill(self) -> bool {
        self.quested
    }
    pub fn validate_for(self, career: Career) -> Result<(), String> {
        self.validate()?;
        if self.quested
            && (!crate::campaign::nation_play(career.campaign())
                || career.xp_of(Job::Samurai)
                    < crate::campaign::progression()?
                        .threshold(75)
                        .ok_or("Missing level 75 progression threshold")?)
        {
            return Err("Quested Great Katana receipt lacks earned Samurai75".into());
        }
        Ok(())
    }
    pub fn validate_quested_weapon_skill(
        self,
        career: Career,
        skills: crate::melee_skills::State,
    ) -> Result<(), String> {
        self.validate_for(career)?;
        if self.quested && (!skills.blades_enabled() || skills.raw(Skill::GreatKatana) < 2500) {
            return Err("Quested Great Katana receipt lacks its earned BSK1 skill".into());
        }
        Ok(())
    }
    pub fn learn_quested_weapon_skill(
        &mut self,
        career: Career,
        skills: crate::melee_skills::State,
    ) -> Result<bool, String> {
        self.validate_for(career)?;
        if self.quested {
            return Ok(false);
        }
        if career.main() != Some(Job::Samurai)
            || crate::melee_skills::career_level(career) < 75
            || !skills.blades_enabled()
            || skills.effective(career, Skill::GreatKatana) < 250
        {
            return Err(
                "Quested Great Katana requires main Samurai 75 and earned skill 250".into(),
            );
        }
        let mut next = *self;
        next.quested = true;
        next.validate_quested_weapon_skill(career, skills)?;
        *self = next;
        Ok(true)
    }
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
    pub fn merits(self) -> crate::samurai::Merits {
        crate::samurai::Merits {
            shikikoyo: self.rank(Merit::Shikikoyo),
            blade_bash: self.rank(Merit::BladeBash),
            ikishoten: self.rank(Merit::Ikishoten),
            overwhelm: self.rank(Merit::Overwhelm),
        }
    }
    pub fn validate(self) -> Result<(), String> {
        if self.claimed & !0x3f != 0
            || (self.claimed & !1 != 0 && !self.claimed(Piece::Weapon))
            || self.ranks.iter().any(|rank| *rank > MERIT_RANK_CAP)
            || self.spent() > MERIT_TOTAL_CAP
        {
            return Err("Invalid Samurai reward state; preserve save".into());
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
        if career.main() != Some(Job::Samurai)
            || crate::melee_skills::career_level(career) < crate::merits::LEVEL
        {
            return Err("Samurai merits require an earned level 75 main Samurai".into());
        }
        if self.rank(row) >= MERIT_RANK_CAP || self.spent() >= MERIT_TOTAL_CAP {
            return Err("Samurai Group-2 merit category is full".into());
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
        if career.main() != Some(Job::Samurai)
            || crate::melee_skills::career_level(career) < crate::merits::LEVEL
        {
            return Err("Samurai merits require an earned level 75 main Samurai".into());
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
        b[..4].copy_from_slice(b"SMW1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16] = self.claimed;
        b[17..21].copy_from_slice(&self.ranks);
        b[21] = u8::from(self.quested);
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown Samurai reward extent".into());
        }
        if b.iter().all(|byte| *byte == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"SMW1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
        {
            return Err("Unknown Samurai reward revision/source; preserve save".into());
        }
        let value = Self {
            claimed: b[16],
            ranks: b[17..21].try_into().unwrap(),
            quested: match b[21] {
                0 => false,
                1 => true,
                _ => return Err("Unknown Samurai quest bit".into()),
            },
        };
        value.validate()?;
        if value.encode() != b {
            return Err("Noncanonical Samurai reward record".into());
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
    fn samurai_artifacts_require_sources_keys_main_job_and_once_only_rewards() {
        validate_runtime().unwrap();
        let c = career(Job::Samurai, 60);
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
        assert_eq!(weapon_catalog()[0].jobs, JOB_MASK);
        assert!(armor_catalog().iter().all(|row| row.jobs == JOB_MASK));
        assert!(b.equip(Some(step(Piece::Weapon).item), c));
        assert_eq!(crate::melee_skills::weapon(b), Skill::GreatKatana);
        assert!(crate::loadout::two_handed(Some(step(Piece::Weapon).item)));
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
    fn samurai_artifact_wrong_area_actor_loss_and_full_bag_are_atomic() {
        let c = career(Job::Samurai, 60);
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
        for id in 0..=40_127 {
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
    fn samurai_merits_spend_real_points_cap_refund_and_preserve_artifacts() {
        let c = career(Job::Samurai, 75);
        let mut pool = crate::merits::Book::default();
        let mut book = Book {
            claimed: 1,
            ..Book::default()
        };
        assert!(book.spend(c, &mut pool, Merit::Shikikoyo).is_err());
        pool.earn(200_000);
        assert!(book
            .spend(career(Job::Samurai, 74), &mut pool, Merit::Shikikoyo)
            .is_err());
        assert!(book
            .spend(career(Job::Warrior, 75), &mut pool, Merit::Shikikoyo)
            .is_err());
        for _ in 0..5 {
            book.spend(c, &mut pool, Merit::Shikikoyo).unwrap();
        }
        let before = (book, pool);
        assert!(book.spend(c, &mut pool, Merit::Shikikoyo).is_err());
        assert_eq!((book, pool), before);
        for _ in 0..5 {
            book.spend(c, &mut pool, Merit::BladeBash).unwrap();
        }
        let before = (book, pool);
        assert!(book.spend(c, &mut pool, Merit::Overwhelm).is_err());
        assert_eq!((book, pool), before);
        assert_eq!(pool.points(), 10);
        assert_eq!(book.merits().shikikoyo, 5);
        assert_eq!(Book::decode(&book.encode()).unwrap(), book);
        assert_eq!(book.respec(c, &mut pool).unwrap(), 10);
        assert_eq!(pool.points(), 20);
        assert_eq!(book.count(), 1);
        assert_eq!(book.spent(), 0);
        assert_eq!(book.respec(c, &mut pool).unwrap(), 0);
        assert_eq!(pool.points(), 20);
    }
    #[test]
    fn samurai_reward_codec_rejects_forgery_and_keeps_old_books_empty() {
        assert_eq!(Book::decode(&[0; RECORD_SIZE]).unwrap(), Book::default());
        for (offset, value) in [(16, 0x80), (16, 2), (17, 6), (21, 2), (4, 2), (8, 0)] {
            let mut bytes = Book::default().encode();
            bytes[offset] = value;
            assert!(Book::decode(&bytes).is_err(), "offset {offset}");
        }
        let mut bytes = Book::default().encode();
        bytes[17..21].copy_from_slice(&[5, 5, 1, 0]);
        assert!(Book::decode(&bytes).is_err());
    }
    #[test]
    fn samurai_quested_skill_requires_earned_native_progress_and_survives_job_changes() {
        let mut c = career(Job::Samurai, 75);
        let mut skills = crate::melee_skills::State::default();
        skills.adopt(c, [0; 4]).unwrap();
        skills.adopt_extension(c, true).unwrap();
        skills.adopt_blades(c, true).unwrap();
        let mut book = Book::default();
        let before = book;
        assert!(book.learn_quested_weapon_skill(c, skills).is_err());
        assert_eq!(book, before);
        for _ in 0..10000 {
            skills.train(c, Skill::GreatKatana, 75);
            if skills.effective(c, Skill::GreatKatana) >= 250 {
                break;
            }
        }
        assert!(skills.effective(c, Skill::GreatKatana) >= 250);
        assert!(book.learn_quested_weapon_skill(c, skills).unwrap());
        assert!(!book.learn_quested_weapon_skill(c, skills).unwrap());
        assert!(book.quested_weapon_skill());
        assert_eq!(book.count(), 0);
        assert_eq!(book.spent(), 0);
        book = Book::decode(&book.encode()).unwrap();
        book.validate_quested_weapon_skill(c, skills).unwrap();
        let mut pool = crate::merits::Book::default();
        pool.earn(10000);
        book.spend(c, &mut pool, Merit::Ikishoten).unwrap();
        assert_eq!(book.respec(c, &mut pool).unwrap(), 1);
        assert!(book.quested_weapon_skill());
        let rules = crate::job_content::rules_for(c).unwrap();
        c.change_main(
            Job::Warrior,
            crate::jobs::ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            },
            rules,
        )
        .unwrap();
        assert_eq!(skills.effective(c, Skill::GreatKatana), 0);
        book.validate_quested_weapon_skill(c, skills).unwrap();
        assert!(Book::default()
            .learn_quested_weapon_skill(c, skills)
            .is_err());
        assert!(book.validate_for(career(Job::Samurai, 74)).is_err());
        assert!(book
            .validate_quested_weapon_skill(c, crate::melee_skills::State::default())
            .is_err());
        let mut forged = book.encode();
        forged[21] = 2;
        assert!(Book::decode(&forged).is_err());
    }
}
