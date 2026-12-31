//! The ten ordinary second-tier and ten quested weapon skills.
//!
//! The only weapon-skill name source this project owns (the 256-ordinal table in
//! slots 10/55701/55733) is not enumerated, so no retail name, ordinal, quest or
//! NPC is asserted here: [`EVERY`] names authored placeholder rows in the
//! reserved own-skill block `42000..42020`, and every threshold, coefficient and
//! the station fee are authored offline policy read from
//! `weapon-skill-unlocks.txt`. See `docs/LEVEL75_LEDGER.md`, Workstream C.
//!
//! The only owned enumeration recorded in the repo is the eight WSK1 name/ordinal
//! pairs at `docs/HANDOFF.md:898-900`; it reaches neither the second tier nor any
//! quest, and new owned reads are closed, so the twenty rows stay era-unverified.
//!
//! An ordinary row is earned by the family's own combat skill above the shipped
//! WSK1 tier, so it holds no state. A quested row is earned by one explicit
//! home-job-station step: main job at the earned level cap, the same family
//! threshold already earned, and the authored gil fee. [`Book`] records the ten
//! quested bits and is persisted in the appended WSU1 extent as save revision 103 /
//! journal revision 89, presented on the F8 weapon-skill page. Nothing here grants a skill or draws a number.
use crate::{
    attributes::Attribute as A,
    jobs::{Career, Job},
    melee_skills::{self, Skill},
    weapon_skills::{self, Id},
};

pub const SOURCE: &str = include_str!("../content/campaign/weapon-skill-unlocks.txt");
/// Independent unlock extent; no frozen WSK1/WSE1/JAB/JAH/JAM/TRT/THF/MHH/FAL/MRT
/// extent widens.
pub const RECORD_SIZE: usize = 32;
/// Reserved authored skill-id block for the twenty placeholder rows.
pub const ID_BASE: u16 = 42_000;
pub const ORDINARY_ROWS: usize = 10;
pub const QUESTED_ROWS: usize = 10;
pub const ROWS: usize = ORDINARY_ROWS + QUESTED_ROWS;
/// Quested rows unlock only at the earned main-job cap.
pub const LEVEL: u8 = 75;

/// The closed set, ordinary rows first, one per weapon family in family order.
pub const EVERY: [Id; ROWS] = [
    Id::SecondHandToHand,
    Id::SecondDagger,
    Id::SecondSword,
    Id::SecondGreatSword,
    Id::SecondAxe,
    Id::SecondGreatAxe,
    Id::SecondScythe,
    Id::SecondPolearm,
    Id::SecondClub,
    Id::SecondStaff,
    Id::QuestedHandToHand,
    Id::QuestedDagger,
    Id::QuestedSword,
    Id::QuestedGreatSword,
    Id::QuestedAxe,
    Id::QuestedGreatAxe,
    Id::QuestedScythe,
    Id::QuestedPolearm,
    Id::QuestedClub,
    Id::QuestedStaff,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Earned by the family's own combat skill; no record.
    Ordinary = 1,
    /// Earned by the authored station step; one record bit.
    Quested = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: Kind,
    pub family: Skill,
    /// Whole skill units the row needs, matching `State::effective`.
    pub threshold: u16,
    /// Authored gil price of the station step; zero for an ordinary row.
    pub fee: u32,
}

const TABLES: [Row; ROWS] = [
    ordinary(Skill::HandToHand, 250),
    ordinary(Skill::Dagger, 240),
    ordinary(Skill::Sword, 200),
    ordinary(Skill::GreatSword, 200),
    ordinary(Skill::Axe, 200),
    ordinary(Skill::GreatAxe, 200),
    ordinary(Skill::Scythe, 200),
    ordinary(Skill::Polearm, 200),
    ordinary(Skill::Club, 225),
    ordinary(Skill::Staff, 200),
    quested(Skill::HandToHand, 250),
    quested(Skill::Dagger, 240),
    quested(Skill::Sword, 200),
    quested(Skill::GreatSword, 200),
    quested(Skill::Axe, 200),
    quested(Skill::GreatAxe, 200),
    quested(Skill::Scythe, 200),
    quested(Skill::Polearm, 200),
    quested(Skill::Club, 225),
    quested(Skill::Staff, 200),
];

/// One authored gil price per quested row.
pub const FEE: u32 = 12_000;

const fn ordinary(family: Skill, threshold: u16) -> Row {
    Row {
        kind: Kind::Ordinary,
        family,
        threshold,
        fee: 0,
    }
}
const fn quested(family: Skill, threshold: u16) -> Row {
    Row {
        kind: Kind::Quested,
        family,
        threshold,
        fee: FEE,
    }
}

const LABELS: [&str; ROWS] = [
    "H2H Second Tier",
    "Dagger Second Tier",
    "Sword Second Tier",
    "Great Sword Second Tier",
    "Axe Second Tier",
    "Great Axe Second Tier",
    "Scythe Second Tier",
    "Polearm Second Tier",
    "Club Second Tier",
    "Staff Second Tier",
    "H2H Awakening",
    "Dagger Awakening",
    "Sword Awakening",
    "Great Sword Awakening",
    "Axe Awakening",
    "Great Axe Awakening",
    "Scythe Awakening",
    "Polearm Awakening",
    "Club Awakening",
    "Staff Awakening",
];

const DEFINITIONS: [weapon_skills::Definition; ROWS] = [
    damage(3, [250, 250, 0, 0, 0, 0, 0], [1000, 1250, 1500]),
    accuracy(4, [0, 300, 0, 300, 0, 0, 0], [0, 10, 20]),
    damage(2, [250, 0, 0, 0, 0, 0, 0], [1500, 1750, 2000]),
    damage(2, [350, 0, 0, 0, 0, 0, 0], [1500, 1750, 2000]),
    damage(3, [300, 0, 0, 0, 0, 0, 0], [1000, 1250, 1500]),
    damage(2, [300, 0, 200, 0, 0, 0, 0], [1250, 1500, 1750]),
    damage(2, [300, 0, 0, 0, 0, 0, 0], [1500, 1750, 2000]),
    damage(3, [300, 200, 0, 0, 0, 0, 0], [1000, 1250, 1500]),
    accuracy(1, [0, 0, 0, 0, 0, 300, 0], [0, 10, 20]),
    damage(2, [200, 0, 0, 0, 0, 200, 0], [1250, 1500, 1750]),
    damage(4, [300, 300, 0, 0, 0, 0, 0], [1250, 1500, 1750]),
    accuracy(5, [0, 350, 0, 350, 0, 0, 0], [0, 15, 30]),
    damage(3, [300, 0, 0, 0, 0, 0, 0], [1750, 2000, 2250]),
    damage(3, [400, 0, 0, 0, 0, 0, 0], [1750, 2000, 2250]),
    damage(4, [350, 0, 0, 0, 0, 0, 0], [1250, 1500, 1750]),
    damage(3, [350, 0, 250, 0, 0, 0, 0], [1500, 1750, 2000]),
    damage(3, [350, 0, 0, 0, 0, 0, 0], [1750, 2000, 2250]),
    damage(4, [350, 250, 0, 0, 0, 0, 0], [1250, 1500, 1750]),
    accuracy(2, [0, 0, 0, 0, 0, 350, 0], [0, 15, 30]),
    damage(3, [250, 0, 0, 0, 0, 250, 0], [1500, 1750, 2000]),
];

const fn damage(hits: u8, wsc: [u16; 7], ftp: [u16; 3]) -> weapon_skills::Definition {
    weapon_skills::Definition {
        hits,
        tp_axis: weapon_skills::TpAxis::Damage,
        // The engine carries exactly one additional effect, Shield Break's
        // authored Ice evasion down; no placeholder row claims another.
        effect: None,
        wsc,
        ftp,
        accuracy: [0; 3],
    }
}
const fn accuracy(hits: u8, wsc: [u16; 7], accuracy: [i16; 3]) -> weapon_skills::Definition {
    weapon_skills::Definition {
        hits,
        tp_axis: weapon_skills::TpAxis::Accuracy,
        effect: None,
        wsc,
        ftp: [1000; 3],
        accuracy,
    }
}

pub fn index(id: Id) -> Option<usize> {
    EVERY.iter().position(|v| *v == id)
}
pub fn from_id(id: u16) -> Option<Id> {
    EVERY.into_iter().find(|v| v.id() == id)
}
pub fn row(id: Id) -> &'static Row {
    &TABLES[index(id).expect("validated weapon skill unlock row")]
}
pub fn label(id: Id) -> &'static str {
    LABELS[index(id).expect("validated weapon skill unlock row")]
}
pub fn family(id: Id) -> Skill {
    row(id).family
}
pub fn kind(id: Id) -> Kind {
    row(id).kind
}
/// Whole skill units, matching `State::effective`; raw skill uses tenths.
pub fn threshold(id: Id) -> u16 {
    row(id).threshold
}
pub fn definition(id: Id) -> &'static weapon_skills::Definition {
    &DEFINITIONS[index(id).expect("validated weapon skill unlock row")]
}
/// A row is open to every job whose own frozen rank for the family is non-zero at
/// the earned cap; no new job table is authored for these rows.
pub fn permitted(id: Id, job: Job) -> bool {
    melee_skills::cap(job, LEVEL, family(id)) > 0
}
fn family_key(skill: Skill) -> &'static str {
    match skill {
        Skill::HandToHand => "h2h",
        Skill::Dagger => "dagger",
        Skill::Sword => "sword",
        Skill::GreatSword => "greatsword",
        Skill::Axe => "axe",
        Skill::GreatAxe => "greataxe",
        Skill::Scythe => "scythe",
        Skill::Polearm => "polearm",
        Skill::Club => "club",
        Skill::Staff => "staff",
        _ => "unsupported",
    }
}
fn family_from_key(key: &str) -> Option<Skill> {
    TABLES
        .iter()
        .map(|r| r.family)
        .find(|family| family_key(*family) == key)
}

pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

fn parse(text: &str) -> Result<Vec<Row>, String> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_WEAPON_SKILL_UNLOCKS 1") {
        return Err("Unknown weapon skill unlock header".into());
    }
    let mut rows: Vec<Row> = Vec::new();
    let mut record = false;
    for line in lines.filter(|l| !l.is_empty()) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields[0] {
            "record" => {
                if fields
                    != [
                        "record",
                        "WSU1",
                        "revision1",
                        "earned-not-granted",
                        "authored-placeholders",
                        "no-new-rng",
                        "strict-families",
                    ]
                    || record
                {
                    return Err("Unknown weapon skill unlock record line".into());
                }
                record = true;
            }
            "policy" => {}
            "skill" if record => {
                let row = check_row(rows.len(), &fields)?;
                rows.push(row);
            }
            _ => return Err("Unknown weapon skill unlock line".into()),
        }
    }
    if !record || rows != TABLES {
        return Err("Incomplete weapon skill unlock table".into());
    }
    Ok(rows)
}

/// Cross-check one source row against the runtime row and its coefficients, then
/// the invariants that only the whole table can prove.
fn check_row(i: usize, fields: &[&str]) -> Result<Row, String> {
    if i >= ROWS {
        return Err("Weapon skill unlock table is too long".into());
    }
    if fields.len() < 8 {
        return Err("Malformed weapon skill unlock row".into());
    }
    let expected = TABLES[i];
    let kind = match fields[1] {
        "ordinary" => Kind::Ordinary,
        "quested" => Kind::Quested,
        _ => return Err("Unknown weapon skill unlock kind".into()),
    };
    let d = &DEFINITIONS[i];
    if kind != expected.kind
        || family_from_key(fields[2]) != Some(expected.family)
        || fields[3].parse::<u16>().ok() != Some(EVERY[i].id())
        || fields[4].parse::<u16>().ok() != Some(expected.threshold)
    {
        return Err("Weapon skill unlock runtime metadata differs from source".into());
    }
    let mut rest = &fields[5..];
    if expected.fee == 0 {
        if fields.iter().any(|word| word.starts_with("fee")) {
            return Err("Ordinary weapon skill rows carry no fee".into());
        }
    } else {
        if rest
            .first()
            .and_then(|word| word.strip_prefix("fee"))
            .and_then(|v| v.parse::<u32>().ok())
            != Some(expected.fee)
        {
            return Err("Weapon skill unlock fee differs from source".into());
        }
        rest = &rest[1..];
    }
    if rest.len() < 2
        || rest[0]
            .strip_prefix("hits")
            .and_then(|v| v.parse::<u8>().ok())
            != Some(d.hits)
        || (rest[1] == "accuracyTP") != (d.tp_axis == weapon_skills::TpAxis::Accuracy)
    {
        return Err("Weapon skill unlock hit/TP rule differs from source".into());
    }
    for (i, attribute) in A::ALL.into_iter().enumerate() {
        let value = fields
            .iter()
            .find_map(|word| word.strip_prefix(attribute.label()))
            .map(|v| v.parse::<u16>())
            .transpose()
            .map_err(|_| "Invalid weapon skill unlock WSC")?
            .unwrap_or(0);
        if value != d.wsc[i] {
            return Err("Weapon skill unlock WSC differs from source".into());
        }
    }
    let ftp = rest
        .iter()
        .find_map(|v| v.strip_prefix("fTP"))
        .ok_or("Missing weapon skill unlock fTP")?
        .split('-')
        .map(str::parse::<u16>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Invalid weapon skill unlock fTP")?;
    let ftp = match ftp.as_slice() {
        [a] => [*a; 3],
        [a, b, c] => [*a, *b, *c],
        _ => return Err("Invalid weapon skill unlock fTP count".into()),
    };
    let accuracy = rest
        .iter()
        .find_map(|v| v.strip_prefix("bonus"))
        .map(|v| {
            v.split(',')
                .map(str::parse::<i16>)
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()
        .map_err(|_| "Invalid weapon skill unlock accuracy")?
        .unwrap_or(vec![0; 3]);
    if ftp != d.ftp || accuracy.as_slice() != d.accuracy {
        return Err("Weapon skill unlock TP/accuracy rule differs from source".into());
    }
    // An ordinary row must sit above the shipped WSK1 tier of its own family, so
    // it can never shadow an already-shipped skill.
    if kind == Kind::Ordinary {
        let shipped = Id::ALL
            .into_iter()
            .filter(|id| id.family() == expected.family)
            .map(|id| id.required_skill())
            .max()
            .unwrap_or(0);
        if expected.threshold <= shipped {
            return Err("Ordinary weapon skill is not above the shipped tier".into());
        }
    }
    Ok(expected)
}

/// The ten earned quested bits. Ordinary rows are earned by skill and are not
/// stored, so this record never widens a frozen extent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    learned: u16,
}

/// re784: bits 10-12 are the station steps of the three retail quest rows
/// with no quested twin (Blade: Ku, Empyreal Arrow, Detonator;
/// `retail_weapon_skills::Quest::Own`). A save without them reads unchanged.
pub const RETAIL_BITS: [u8; 3] = [10, 11, 12];
const MASK: u16 = (1 << (QUESTED_ROWS + RETAIL_BITS.len())) - 1;

impl Book {
    /// True only for a quested row the player has awoken.
    pub fn learned(self, id: Id) -> bool {
        bit(id).is_some_and(|b| self.learned & b != 0)
    }
    /// The one way a quested bit arrives; false when the row is ordinary or
    /// already learned, so a repeated step changes nothing.
    pub fn learn(&mut self, id: Id) -> bool {
        let Some(b) = bit(id) else {
            return false;
        };
        if self.learned & b != 0 {
            return false;
        }
        self.learned |= b;
        true
    }
    /// re784: a retail quest row's own bit (10-12).
    pub fn learned_bit(self, bit: u8) -> bool {
        RETAIL_BITS.contains(&bit) && self.learned & (1 << bit) != 0
    }
    /// re784: set a retail quest row's own bit; false when already set.
    pub fn learn_bit(&mut self, bit: u8) -> bool {
        if !RETAIL_BITS.contains(&bit) || self.learned & (1 << bit) != 0 {
            return false;
        }
        self.learned |= 1 << bit;
        true
    }
    pub fn learned_count(self) -> u32 {
        self.learned.count_ones()
    }
    pub fn validate(self) -> Result<(), String> {
        validate_definition()?;
        if self.learned & !MASK != 0 {
            return Err("Invalid weapon skill unlock record; preserve save".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.learned != 0 {
            b[..4].copy_from_slice(b"WSU1");
            b[4..8].copy_from_slice(&1u32.to_le_bytes());
            b[8..16].copy_from_slice(&identity().to_le_bytes());
            b[16..18].copy_from_slice(&self.learned.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown weapon skill unlock extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        validate_definition()?;
        if &b[..4] != b"WSU1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[18..] != [0; RECORD_SIZE - 18]
        {
            return Err(
                "Unknown weapon skill unlock revision/source/padding; preserve save".into(),
            );
        }
        let book = Self {
            learned: u16::from_le_bytes(b[16..18].try_into().unwrap()),
        };
        book.validate()?;
        Ok(book)
    }
}

fn bit(id: Id) -> Option<u16> {
    let i = index(id)?;
    (TABLES[i].kind == Kind::Quested).then(|| 1 << (i - ORDINARY_ROWS))
}

/// The ordinary command's gate for a row that is already in the catalog: only a
/// quested row can be locked, and only before its station step.
pub fn unlock_blocker(book: Book, id: Id) -> Option<&'static str> {
    let i = index(id)?;
    match TABLES[i].kind {
        Kind::Ordinary => None,
        Kind::Quested if book.learned(id) => None,
        Kind::Quested => Some("Awaken this weapon skill at your home job station first"),
    }
}

/// Why the station step would fail, without mutating anything. The same
/// predicate backs the ordinary command, so the answer cannot drift.
pub fn learn_reason(
    career: Career,
    skills: melee_skills::State,
    book: Book,
    gil: u32,
    id: Id,
) -> Option<&'static str> {
    let Some(i) = index(id) else {
        return Some("This weapon skill is earned by combat skill, not awakened");
    };
    let expected = &TABLES[i];
    if expected.kind != Kind::Quested {
        return Some("This weapon skill is earned by combat skill, not awakened");
    }
    if book.learned(id) {
        return Some("Weapon skill already awakened");
    }
    if career.main().is_none() {
        return Some("Earned campaign job required");
    }
    if melee_skills::career_level(career) < LEVEL {
        return Some("Main job must reach the earned level cap");
    }
    if skills.effective(career, expected.family) < expected.threshold {
        return Some("Earn the required combat skill");
    }
    if gil < expected.fee {
        return Some("Not enough gil");
    }
    None
}

pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"ffxi-weapon-skill-unlocks-v1\0".as_slice(),
            SOURCE.as_bytes(),
            &weapon_skills::identity().to_le_bytes(),
            &melee_skills::identity().to_le_bytes(),
        ]
        .concat(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::Campaign;

    fn career_at(level: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(crate::jobs::Job::Warrior, Campaign::SanDoria)
                .unwrap();
        if level > 50 {
            c.unlock_first_limit_break().unwrap();
            c.unlock_mountains().unwrap();
            c.unlock_crests().unwrap();
            c.unlock_clouds().unwrap();
            c.unlock_stars().unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }
    /// Real growth to one whole-skill threshold; a state below a row's own
    /// threshold is what an unearned row looks like.
    fn trained(c: Career, family: Skill, value: u16) -> melee_skills::State {
        let mut s = melee_skills::State::default();
        s.adopt(c, [0; 4]).unwrap();
        let level = melee_skills::career_level(c);
        for _ in 0..16384 {
            if s.effective(c, family) >= value {
                break;
            }
            s.train(c, family, level);
        }
        assert!(s.effective(c, family) >= value, "bounded skill growth");
        s
    }
    fn fighter() -> crate::physical::Fighter {
        crate::physical::Fighter {
            level: 50,
            stats: crate::attributes::Values([100, 50, 80, 50, 50, 50, 40]),
            damage: 40,
            rank: 4,
            attack: 100,
            defense: 100,
            accuracy: 100,
            evasion: 100,
            staff: false,
            critical: false,
            critical_bonus: 0,
            critical_evasion: 0,
            critical_damage: 0,
            critical_defense: 0,
            damage_limit: 0,
            immune: false,
        }
    }
    fn fields(line: &'static str) -> Vec<&'static str> {
        line.split_whitespace().collect()
    }
    /// The same row with one token replaced by another word of the static source.
    fn replaced(fields: &[&'static str], at: usize, value: &'static str) -> Vec<&'static str> {
        let mut next = fields.to_vec();
        next[at] = value;
        next
    }

    #[test]
    fn weapon_skill_unlocks_source_rows_reject_id_family_threshold_fee_and_coefficient_mismatch() {
        validate_definition().unwrap();
        assert_eq!(EVERY.len(), ROWS);
        assert_eq!(TABLES.len(), ROWS);
        assert_eq!(DEFINITIONS.len(), ROWS);
        let lines: Vec<&'static str> = SOURCE
            .lines()
            .filter(|line| line.starts_with("skill "))
            .collect();
        assert_eq!(lines.len(), ROWS);
        for (i, line) in lines.iter().enumerate() {
            let words = fields(line);
            check_row(i, &words).unwrap();
        }
        // A row out of family order, or one that duplicates its twin, rejects.
        assert!(check_row(1, &fields(lines[0])).is_err());
        // Authored identity, family, threshold and fee are all bound to source.
        let ordinary = fields(lines[0]);
        for (at, value) in [(1, "quested"), (2, "dagger"), (3, "42019"), (4, "5")] {
            assert!(
                check_row(0, &replaced(&ordinary, at, value)).is_err(),
                "column {at} must be source-bound"
            );
        }
        assert!(check_row(0, &replaced(&ordinary, 5, "fee12000")).is_err());
        let quested = fields(lines[ORDINARY_ROWS]);
        assert!(check_row(ORDINARY_ROWS, &replaced(&quested, 5, "fee1")).is_err());
        assert!(check_row(ORDINARY_ROWS, &replaced(&quested, 5, "hits4")).is_err());
        // Coefficients and the TP axis are parsed independently of the tables.
        for (from, to) in [
            ("hits3", "hits9"),
            ("STR250", "STR9"),
            ("DEX250", "DEX9"),
            ("fTP1000-1250-1500", "fTP9"),
            ("damageTP", "accuracyTP"),
        ] {
            let at = ordinary.iter().position(|word| *word == from).unwrap();
            assert!(
                check_row(0, &replaced(&ordinary, at, to)).is_err(),
                "{from} must be source-bound"
            );
        }
        let club = fields(lines[8]);
        let at = club
            .iter()
            .position(|word| *word == "bonus0,10,20")
            .unwrap();
        assert!(check_row(8, &replaced(&club, at, "bonus0,0,0")).is_err());
        // The header, the record line and the row count are strict too.
        assert!(
            parse(&SOURCE.replace("FFXI_WEAPON_SKILL_UNLOCKS 1", "FFXI_WEAPON_SKILLS 1")).is_err()
        );
        assert!(parse(&SOURCE.replace("earned-not-granted", "granted")).is_err());
        assert!(parse(&SOURCE.replace("record WSU1", "record WSU2")).is_err());
        assert!(parse(&SOURCE.replacen(lines[3], "", 1)).is_err());
        let before_record = SOURCE.replace("record WSU1 revision1 earned-not-granted authored-placeholders no-new-rng strict-families\n", "");
        assert!(parse(&before_record).is_err());
        assert!(parse(&format!(
            "{SOURCE}skill ordinary h2h 42020 250 hits3 damageTP STR250 DEX250 fTP1000-1250-1500\n"
        ))
        .is_err());
    }

    #[test]
    fn weapon_skill_unlocks_ordinary_rows_are_earned_by_skill_and_hold_no_state() {
        let c = career_at(75);
        for id in EVERY
            .into_iter()
            .filter(|id| row(*id).kind == Kind::Ordinary)
        {
            // Nothing but the family's own combat skill unlocks an ordinary row,
            // and it always sits above the family's shipped WSK1 tier.
            let shipped = Id::ALL
                .into_iter()
                .filter(|shipped| shipped.family() == family(id))
                .map(|shipped| shipped.required_skill())
                .max()
                .unwrap_or(0);
            assert!(threshold(id) > shipped, "{}", label(id));
            assert_eq!(unlock_blocker(Book::default(), id), None);
            assert_eq!(
                learn_reason(
                    c,
                    melee_skills::State::default(),
                    Book::default(),
                    u32::MAX,
                    id
                ),
                Some("This weapon skill is earned by combat skill, not awakened")
            );
            assert!(!Book::default().learn(id) && !Book::default().learned(id));
        }
        // Every weapon family carries exactly one ordinary and one quested row.
        for row in &TABLES[..ORDINARY_ROWS] {
            assert_eq!(row.kind, Kind::Ordinary);
            assert_eq!(
                EVERY
                    .into_iter()
                    .filter(|id| family(*id) == row.family && kind(*id) == Kind::Quested)
                    .count(),
                1,
                "{:?}",
                row.family
            );
        }
        // Permissions come from the frozen job ranks, never a new job table.
        assert!(permitted(Id::SecondHandToHand, crate::jobs::Job::Monk));
        assert!(!permitted(
            Id::SecondHandToHand,
            crate::jobs::Job::WhiteMage
        ));
        assert!(permitted(Id::QuestedStaff, crate::jobs::Job::BlackMage));
    }

    #[test]
    fn weapon_skill_unlocks_quested_step_needs_the_cap_the_family_skill_and_the_fee() {
        let id = Id::QuestedSword;
        let fee = row(id).fee;
        let c = career_at(75);
        let earned = trained(c, Skill::Sword, threshold(id));
        let book = Book::default();
        assert_eq!(learn_reason(c, earned, book, 0, id), Some("Not enough gil"));
        assert_eq!(
            learn_reason(c, earned, book, fee - 1, id),
            Some("Not enough gil")
        );
        assert_eq!(learn_reason(c, earned, book, fee, id), None);
        // A whole tier short of the family skill is unearned whatever the purse.
        assert_eq!(
            learn_reason(
                c,
                trained(c, Skill::Sword, threshold(id) - 1),
                book,
                fee,
                id
            ),
            Some("Earn the required combat skill")
        );
        // So is a main job below the earned level cap.
        let low = career_at(60);
        assert_eq!(
            learn_reason(low, trained(low, Skill::Sword, 5), book, fee, id),
            Some("Main job must reach the earned level cap")
        );
        // A career with no earned main job cannot awaken anything.
        assert_eq!(
            learn_reason(
                Career::default(),
                melee_skills::State::default(),
                book,
                fee,
                id
            ),
            Some("Earned campaign job required")
        );
        // Learning is once only and never changes an unlearned neighbour.
        let mut book = Book::default();
        assert!(!book.learned(id));
        assert!(book.learn(id));
        assert!(!book.learn(id));
        assert!(book.learned(id));
        assert_eq!(book.learned_count(), 1);
        assert!(!book.learned(Id::QuestedStaff));
        assert_eq!(unlock_blocker(book, id), None);
        assert_eq!(
            unlock_blocker(book, Id::QuestedStaff),
            Some("Awaken this weapon skill at your home job station first")
        );
        assert!(matches!(
            learn_reason(c, earned, book, fee, id),
            Some("Weapon skill already awakened")
        ));
    }

    #[test]
    fn weapon_skill_unlocks_book_round_trips_and_rejects_out_of_mask_or_future_bytes() {
        let id = Id::QuestedGreatSword;
        assert_eq!(Book::default().encode(), [0; RECORD_SIZE]);
        assert_eq!(Book::decode(&[0; RECORD_SIZE]).unwrap(), Book::default());
        let mut book = Book::default();
        assert!(book.learn(id));
        book.validate().unwrap();
        let bytes = book.encode();
        assert_eq!(&bytes[..4], b"WSU1");
        assert_eq!(Book::decode(&bytes).unwrap(), book);
        assert_eq!(
            Book::decode(&bytes[..RECORD_SIZE - 1]).unwrap_or_default(),
            Book::default()
        );
        // Header, revision, identity, the learned word and padding are all bound.
        for at in [0, 4, 8, 18, 24, RECORD_SIZE - 1] {
            let mut bad = bytes;
            bad[at] ^= 1;
            assert!(
                Book::decode(&bad).is_err(),
                "byte {at} must be source-bound"
            );
        }
        assert!(Book::decode(&bytes[..RECORD_SIZE - 1]).is_err());
        // A bit outside the ten authored quested rows is not a valid record.
        let mut outside = bytes;
        outside[16..18].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(Book::decode(&outside).is_err());
    }

    #[test]
    fn weapon_skill_unlocks_definitions_feed_the_shared_damage_accuracy_and_tp_path() {
        let a = fighter();
        let d = fighter();
        for id in EVERY {
            assert_eq!(Id::from_id(id.id()).unwrap(), id);
            assert_eq!(
                weapon_skills::definition(id) as *const weapon_skills::Definition,
                definition(id) as *const weapon_skills::Definition
            );
            assert_eq!(id.family(), family(id));
            assert_eq!(id.name(), label(id));
            assert_eq!(id.required_skill(), threshold(id));
            assert_eq!(definition(id).effect, None, "{}", label(id));
            assert!(definition(id).hits >= 1 && definition(id).hits <= 5);
            // The shared consumer resolves every authored row.
            assert!(weapon_skills::hit_chance(id, 1000, a, d) >= 20);
            assert_eq!(weapon_skills::tp_return(1, 240), 10);
        }
        // The shared base/fTP stage computes the authored second tier, distinct
        // from the family's shipped row: (DMG 40 + fSTR 6 + WSC) before fTP.
        assert_eq!(
            weapon_skills::base_damage(Id::HardSlash, 0, 1000, a, d),
            114
        );
        assert_eq!(
            weapon_skills::base_damage(Id::SecondGreatSword, 0, 1000, a, d),
            121
        );
        assert_eq!(
            weapon_skills::base_damage(Id::SecondGreatSword, 1, 1000, a, d),
            81
        );
        assert_eq!(
            weapon_skills::base_damage(Id::QuestedGreatSword, 0, 1000, a, d),
            150
        );
        assert_eq!(definition(Id::SecondGreatSword).hits, 2);
        assert_eq!(definition(Id::QuestedGreatSword).hits, 3);
        // The authored accuracy axis keeps its TP bonus on the shared roll, read
        // below the shared clamp so the authored bonus is what moves.
        let mut evasive = d;
        evasive.evasion = 200;
        assert_eq!(
            weapon_skills::hit_chance(Id::QuestedDagger, 3000, a, evasive)
                - weapon_skills::hit_chance(Id::QuestedDagger, 1000, a, evasive),
            30
        );
        assert_eq!(
            weapon_skills::hit_chance(Id::SecondClub, 3000, a, evasive)
                - weapon_skills::hit_chance(Id::SecondClub, 1000, a, evasive),
            20
        );
    }
}
