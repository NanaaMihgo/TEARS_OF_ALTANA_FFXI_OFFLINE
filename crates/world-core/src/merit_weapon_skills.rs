//! The six earned merit weapon skills, one unordered row per job.
//!
//! The only weapon-skill name source this project owns is not enumerated, so no
//! retail name, ordinal, job chart or coefficient is asserted here: [`EVERY`]
//! names authored placeholder rows in the reserved own-skill block
//! `42030..42036`, and every family, hit count and coefficient is authored
//! offline policy read from `merit-weapon-skills.txt`. See
//! `docs/LEVEL75_LEDGER.md`, JAB8 batch 2.
//!
//! No owned table enumerates merit weapon skills; the only dated anchor is the
//! 2006-07-25 group-2 merit set, which fixes an era date and no name.
//!
//! A row is earned one way: one earned merit point from the existing
//! [`crate::merits::Book`] spent at the checked home job station, which sets the
//! row's own bit in [`Book`] ([`learn`]). It is then used on the shared
//! [`crate::weapon_skills::resolve_hit`] damage/accuracy/TP path, so this pack
//! adds no second combat formula and no RNG. The row's job must be the main job
//! at the earned level cap; a support job never earns one. The six bits
//! ([`Book`]) and [`Context`]'s one adoption flag are saved progress in the
//! appended MWS1 save104/journal r90 record; neither widens a frozen extent.
use crate::{
    attributes::Attribute as A,
    jobs::{Career, Job},
    melee_skills::Skill,
    merits,
    weapon_skills::{self, Id},
};

pub const SOURCE: &str = include_str!("../content/campaign/merit-weapon-skills.txt");
/// Independent own record; no frozen WSK1/WSU1/SCB1/JAB/JAH/JAM/MRT1 extent
/// widens.
pub const RECORD_SIZE: usize = 64;
/// Reserved authored skill-id block, directly above the twenty unlock rows.
pub const ID_BASE: u16 = 42_030;
pub const ROWS: usize = 6;
/// A row's own job must be the main job at the earned level cap.
pub const LEVEL: u8 = 75;
/// One earned merit per row, from the existing merits pool.
pub const COST: u32 = crate::merits::ROW_COST as u32;
/// The shared weapon-skill path's TP minimum; a use spends all current TP.
pub const TP: u16 = 1_000;

/// The closed set, one row per job in job order.
pub const EVERY: [Id; ROWS] = [
    Id::MeritWarrior,
    Id::MeritMonk,
    Id::MeritWhiteMage,
    Id::MeritBlackMage,
    Id::MeritRedMage,
    Id::MeritThief,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub job: Job,
    /// The weapon family the row swings with, so the equip gate stays the
    /// shared one: the equipped weapon must be this family.
    pub family: Skill,
}

const fn spec(job: Job, family: Skill) -> Row {
    Row { job, family }
}

const TABLES: [Row; ROWS] = [
    spec(Job::Warrior, Skill::GreatAxe),
    spec(Job::Monk, Skill::HandToHand),
    spec(Job::WhiteMage, Skill::Club),
    spec(Job::BlackMage, Skill::Staff),
    spec(Job::RedMage, Skill::Sword),
    spec(Job::Thief, Skill::Dagger),
];

const LABELS: [&str; ROWS] = [
    "Warrior Merit Skill",
    "Monk Merit Skill",
    "White Mage Merit Skill",
    "Black Mage Merit Skill",
    "Red Mage Merit Skill",
    "Thief Merit Skill",
];

const DEFINITIONS: [weapon_skills::Definition; ROWS] = [
    damage(2, [300, 0, 200, 0, 0, 0, 0], [1500, 1750, 2000]),
    damage(3, [250, 250, 0, 0, 0, 0, 0], [1250, 1500, 1750]),
    accuracy(2, [0, 0, 0, 0, 0, 300, 0], [0, 10, 20]),
    damage(2, [0, 0, 0, 0, 300, 0, 0], [1500, 1750, 2000]),
    damage(3, [0, 250, 0, 0, 250, 0, 0], [1250, 1500, 1750]),
    accuracy(4, [0, 300, 0, 300, 0, 0, 0], [0, 10, 20]),
];

const fn damage(hits: u8, wsc: [u16; 7], ftp: [u16; 3]) -> weapon_skills::Definition {
    weapon_skills::Definition {
        hits,
        tp_axis: weapon_skills::TpAxis::Damage,
        // The engine carries exactly one additional effect, Shield Break's
        // authored Ice evasion down; no merit row claims another.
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
        ftp: [1_000; 3],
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
    &TABLES[index(id).expect("validated merit weapon skill row")]
}
pub fn label(id: Id) -> &'static str {
    LABELS[index(id).expect("validated merit weapon skill row")]
}
pub fn job(id: Id) -> Job {
    row(id).job
}
pub fn family(id: Id) -> Skill {
    row(id).family
}
pub fn definition(id: Id) -> &'static weapon_skills::Definition {
    &DEFINITIONS[index(id).expect("validated merit weapon skill row")]
}
/// Every merit row is main-job only: a support job never earns or uses one.
pub fn permitted(id: Id, job: Job) -> bool {
    index(id).is_some_and(|_| row(id).job == job)
}

fn job_key(job: Job) -> &'static str {
    match job {
        Job::Warrior => "war",
        Job::Monk => "mnk",
        Job::WhiteMage => "whm",
        Job::BlackMage => "blm",
        Job::RedMage => "rdm",
        Job::Thief => "thf",
        Job::Paladin => "pld",
        Job::DarkKnight => "drk",
        Job::Beastmaster => "bst",
        Job::Bard => "brd",
        Job::Ranger => "rng",
        Job::Samurai => "sam",
        Job::Ninja => "nin",
        Job::Dragoon => "drg",
        Job::Summoner => "smn",
        Job::BlueMage => "blu",
        Job::Corsair => "cor",
        Job::Puppetmaster => "pup",
        Job::Dancer => "dnc",
        Job::Scholar => "sch",
        Job::Geomancer => "geo",
        Job::RuneFencer => "run",
    }
}
/// Keys are stable for the whole roster, but only an encoded job may hold a
/// merit row today: the six-row table is what the pack was authored for.
fn job_from_key(key: &str) -> Option<Job> {
    Job::ALL.into_iter().find(|job| job_key(*job) == key)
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

pub fn identity() -> u64 {
    identity_with_merits(merits::identity())
}

fn identity_with_merits(merit_identity: u64) -> u64 {
    crate::area::fingerprint(
        &[
            b"ffxi-merit-weapon-skills-v1\0".as_slice(),
            SOURCE.as_bytes(),
            &weapon_skills::identity().to_le_bytes(),
            &merit_identity.to_le_bytes(),
            &crate::melee_skills::identity().to_le_bytes(),
        ]
        .concat(),
    )
}

fn parse(text: &str) -> Result<Vec<Row>, String> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_MERIT_WEAPON_SKILLS 1") {
        return Err("Unknown merit weapon skill header".into());
    }
    let mut rows: Vec<Row> = Vec::new();
    let mut record = false;
    for line in lines.filter(|l| !l.is_empty()) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields.first().copied() {
            Some("record") => {
                if fields
                    != [
                        "record",
                        "MWS1",
                        "revision1",
                        "one-row-per-job",
                        "earned-not-granted",
                        "authored-placeholders",
                        "no-new-rng",
                        "in-memory-six-bits",
                    ]
                    || record
                {
                    return Err("Unknown merit weapon skill record line".into());
                }
                record = true;
            }
            Some("policy") => {}
            Some("skill") if record => rows.push(check_row(&fields)?),
            _ => return Err("Unknown merit weapon skill line".into()),
        }
    }
    if !record {
        return Err("Merit weapon skill record line is missing".into());
    }
    if rows.len() < ROWS {
        return Err("Merit weapon skill table has a job gap".into());
    }
    if rows.len() > ROWS {
        return Err("Merit weapon skill table has a surplus row".into());
    }
    for (i, row) in rows.iter().enumerate() {
        if rows[..i].iter().any(|previous| previous.job == row.job) {
            return Err("Duplicate merit weapon skill row".into());
        }
        if *row != TABLES[i] {
            return Err("Merit weapon skill rows are out of job order".into());
        }
    }
    Ok(rows)
}

/// Cross-check one source row against the runtime row at its own ordinal, then
/// the row's authored coefficients. Every parse failure names its own cause: an
/// unknown job/family/kind, an ordinal outside the reserved block, an
/// out-of-range hit count, WSC ratio, fTP or accuracy bonus, or a row whose
/// job/family/kind does not match the ordinal it claims.
fn check_row(fields: &[&str]) -> Result<Row, String> {
    if fields.len() < 8 {
        return Err("Malformed merit weapon skill row".into());
    }
    if fields[1] != "merit" {
        return Err("Unknown merit weapon skill kind".into());
    }
    let job = job_from_key(fields[2]).ok_or("Unknown merit weapon skill job")?;
    let family = family_from_key(fields[3]).ok_or("Unknown merit weapon skill family")?;
    let id: u16 = fields[4]
        .parse()
        .map_err(|_| "Invalid merit weapon skill id")?;
    let slot = id
        .checked_sub(ID_BASE)
        .filter(|slot| usize::from(*slot) < ROWS)
        .ok_or("Merit weapon skill id outside the reserved block")? as usize;
    let expected = TABLES[slot];
    if expected.job != job || expected.family != family {
        return Err("Merit weapon skill job/family differs from its ordinal".into());
    }
    let d = &DEFINITIONS[slot];
    if fields[5]
        .strip_prefix("hits")
        .and_then(|v| v.parse::<u8>().ok())
        != Some(d.hits)
        || !(1..=5).contains(&d.hits)
    {
        return Err("Merit weapon skill hit count differs from source".into());
    }
    let axis = match fields[6] {
        "damageTP" => weapon_skills::TpAxis::Damage,
        "accuracyTP" => weapon_skills::TpAxis::Accuracy,
        _ => return Err("Unknown merit weapon skill TP axis".into()),
    };
    if axis != d.tp_axis {
        return Err("Merit weapon skill TP axis differs from source".into());
    }
    for (i, attribute) in A::ALL.into_iter().enumerate() {
        let value = fields
            .iter()
            .find_map(|word| word.strip_prefix(attribute.label()))
            .map(|v| v.parse::<u16>())
            .transpose()
            .map_err(|_| "Invalid merit weapon skill WSC")?
            .unwrap_or(0);
        if value > 1_000 {
            return Err("Merit weapon skill WSC out of range".into());
        }
        if value != d.wsc[i] {
            return Err("Merit weapon skill WSC differs from source".into());
        }
    }
    let ftp = fields
        .iter()
        .find_map(|v| v.strip_prefix("fTP"))
        .ok_or("Missing merit weapon skill fTP")?
        .split('-')
        .map(str::parse::<u16>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Invalid merit weapon skill fTP")?;
    let ftp = match ftp.as_slice() {
        [a] => [*a; 3],
        [a, b, c] => [*a, *b, *c],
        _ => return Err("Invalid merit weapon skill fTP count".into()),
    };
    if ftp.iter().any(|value| !(TP..=3_000).contains(value)) {
        return Err("Merit weapon skill fTP out of range".into());
    }
    if ftp != d.ftp {
        return Err("Merit weapon skill TP rule differs from source".into());
    }
    let bonus = fields
        .iter()
        .find_map(|v| v.strip_prefix("bonus"))
        .map(|v| {
            v.split(',')
                .map(str::parse::<i16>)
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()
        .map_err(|_| "Invalid merit weapon skill accuracy")?
        .unwrap_or(vec![0; 3]);
    if bonus.iter().any(|value| !(-100..=100).contains(value)) {
        return Err("Merit weapon skill accuracy bonus out of range".into());
    }
    if bonus.as_slice() != d.accuracy {
        return Err("Merit weapon skill accuracy rule differs from source".into());
    }
    Ok(expected)
}

/// The six learned bits. No gil fee, family-skill tier or group-2 allocation
/// sets one: only the earned station step in [`learn`] does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    learned: u8,
}

const MASK: u8 = (1 << ROWS) - 1;

impl Book {
    pub fn learned(self, id: Id) -> bool {
        bit(id).is_some_and(|b| self.learned & b != 0)
    }
    /// The one way a row's bit arrives; false for a non-merit row or an already
    /// learned row, so a repeated step changes nothing.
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
    pub fn learned_count(self) -> u32 {
        self.learned.count_ones()
    }
    pub fn validate(self) -> Result<(), String> {
        validate_definition()?;
        if self.learned & !MASK != 0 {
            return Err("Invalid merit weapon skill record; nothing to preserve".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(b"MWS1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16] = self.learned;
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown merit weapon skill extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        validate_definition()?;
        if &b[..4] != b"MWS1"
            || b[4..8] != 1u32.to_le_bytes()
            || ![
                identity(),
                identity_with_merits(merits::previous_identity()),
                identity_with_merits(merits::older_identity()),
                identity_with_merits(merits::oldest_identity()),
            ]
            .iter()
            .any(|identity| b[8..16] == identity.to_le_bytes())
            || b[17..] != [0; RECORD_SIZE - 17]
        {
            return Err("Unknown merit weapon skill revision/source/padding".into());
        }
        let book = Self { learned: b[16] };
        book.validate()?;
        Ok(book)
    }
}

fn bit(id: Id) -> Option<u8> {
    index(id).map(|i| 1 << i)
}

/// The pack's own one-time adoption, saved as the single byte after [`Book`]'s
/// record in the MWS1 save104 extent. Adoption is one-way: the journal refuses
/// to commit a record that drops it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context {
    adopted: bool,
}

impl Context {
    pub fn adopted(self) -> bool {
        self.adopted
    }
    /// Restore the one saved adoption bit; the record carries no other state.
    pub fn from_adopted(adopted: bool) -> Self {
        Self { adopted }
    }
    /// Adoption requires the earned campaign and an earned main job; it grants
    /// no point, skill or row.
    pub fn adopt(&mut self, career: Career, ready: bool) -> Result<bool, String> {
        validate_definition()?;
        if !ready || career.main().is_none() || !crate::campaign::nation_play(career.campaign()) {
            return Err("Merit weapon skills require the complete earned campaign".into());
        }
        let changed = !self.adopted;
        self.adopted = true;
        Ok(changed)
    }
    pub fn validate(self, career: Career, ready: bool) -> Result<(), String> {
        if self.adopted {
            Self::default().adopt(career, ready)?;
        }
        Ok(())
    }
}

/// Why a merit row's station step would fail, without mutating anything. The
/// same predicate backs the ordinary command, so the answer cannot drift.
pub fn learn_reason(
    career: Career,
    merits: merits::Book,
    pack: Context,
    book: Book,
    id: Id,
) -> Option<&'static str> {
    let Some(slot) = index(id) else {
        return Some("This weapon skill is not an earned merit row");
    };
    if !pack.adopted() {
        return Some("Adopt merit weapon skills at your home job station first");
    }
    if career.main() != Some(TABLES[slot].job) || crate::melee_skills::career_level(career) < LEVEL
    {
        return Some("Merit weapon skills belong to the main job at the earned level cap");
    }
    if book.learned(id) {
        return Some("Merit weapon skill already learned");
    }
    if merits.points() < COST {
        return Some("Not enough merit points");
    }
    None
}

/// The station step: the row's bit and one earned merit from the existing pool,
/// or nothing at all.
pub fn learn(
    career: Career,
    merits: &mut merits::Book,
    pack: Context,
    book: &mut Book,
    id: Id,
) -> Result<bool, String> {
    if let Some(reason) = learn_reason(career, *merits, pack, *book, id) {
        return Err(reason.into());
    }
    if !book.learn(id) {
        return Err("Merit weapon skill already learned".into());
    }
    merits.spend_point()?;
    Ok(true)
}

/// Why a learned row still cannot be used, without mutating anything. A row the
/// career never spent a point on is refused here, never silently stubbed.
pub fn use_blocker(career: Career, pack: Context, book: Book, id: Id) -> Option<&'static str> {
    let slot = index(id)?;
    if !pack.adopted() {
        return Some("Adopt merit weapon skills at your home job station first");
    }
    if career.main() != Some(TABLES[slot].job) || crate::melee_skills::career_level(career) < LEVEL
    {
        return Some("Merit weapon skills belong to the main job at the earned level cap");
    }
    if !book.learned(id) {
        return Some("Spend an earned merit on this row at your home job station first");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::Campaign;

    fn career_at(job: Job, level: u8) -> Career {
        let mut c = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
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
    fn funded(points: u32) -> merits::Book {
        let mut book = merits::Book::default();
        book.earn(merits::POINTS_PER_EXCESS * points);
        book
    }
    fn adopted() -> Context {
        let mut pack = Context::default();
        pack.adopt(career_at(Job::Warrior, LEVEL), true).unwrap();
        pack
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
            immune: false,
        }
    }
    fn source_rows() -> Vec<&'static str> {
        SOURCE
            .lines()
            .filter(|line| line.starts_with("skill "))
            .collect()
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
    fn merit_weapon_skills_source_is_six_job_rows_with_the_authored_definitions() {
        validate_definition().unwrap();
        assert_eq!(ROWS, 6);
        assert_eq!(EVERY.len(), ROWS);
        assert_eq!(TABLES.len(), ROWS);
        assert_eq!(DEFINITIONS.len(), ROWS);
        // Exactly one row per job, in job order, at a consecutive reserved id.
        for (i, expected_job) in Job::ALL.into_iter().enumerate() {
            assert_eq!(job(EVERY[i]), expected_job);
            assert_eq!(EVERY[i].id(), ID_BASE + i as u16);
            assert_eq!(
                EVERY
                    .into_iter()
                    .filter(|id| job(*id) == expected_job)
                    .count(),
                1
            );
        }
        // Each row carries its own family, and the shared catalogue agrees.
        for id in EVERY {
            assert_eq!(Id::from_id(id.id()).unwrap(), id);
            assert_eq!(id.name(), label(id));
            assert_eq!(id.family(), family(id));
            assert_eq!(
                weapon_skills::definition(id) as *const weapon_skills::Definition,
                definition(id) as *const weapon_skills::Definition
            );
            assert_eq!(definition(id).effect, None, "{}", label(id));
            assert!((1..=5).contains(&definition(id).hits));
            // Main-job only: no support job earns a merit row.
            assert!(permitted(id, job(id)));
            for other in Job::ALL.into_iter().filter(|job| *job != self::job(id)) {
                assert!(!permitted(id, other), "{} for {other:?}", label(id));
            }
        }
        assert!(!permitted(Id::MeritWarrior, Job::Thief));
        assert_eq!(family(Id::MeritThief), Skill::Dagger);
    }

    #[test]
    fn merit_weapon_skills_source_rows_reject_malformed_unknown_out_of_range_and_mismatch() {
        let lines = source_rows();
        assert_eq!(lines.len(), ROWS);
        for (i, line) in lines.iter().enumerate() {
            let words = fields(line);
            check_row(&words).unwrap();
            // Job and family are bound to the row's own ordinal.
            let other_job = if job(EVERY[i]) == Job::Warrior {
                "thf"
            } else {
                "war"
            };
            let other_family = if family(EVERY[i]) == Skill::Staff {
                "club"
            } else {
                "staff"
            };
            assert!(
                check_row(&replaced(&words, 2, other_job)).is_err(),
                "row {i} job"
            );
            assert!(
                check_row(&replaced(&words, 3, other_family)).is_err(),
                "row {i} family"
            );
        }
        let war = fields(lines[0]);
        // Malformed: a row that stops before its coefficients.
        assert_eq!(
            check_row(&war[..6]).unwrap_err(),
            "Malformed merit weapon skill row"
        );
        // Unknown job, family, kind and TP axis.
        assert_eq!(
            check_row(&replaced(&war, 2, "nin")).unwrap_err(),
            "Unknown merit weapon skill job"
        );
        assert_eq!(
            check_row(&replaced(&war, 3, "katana")).unwrap_err(),
            "Unknown merit weapon skill family"
        );
        assert_eq!(
            check_row(&replaced(&war, 1, "quested")).unwrap_err(),
            "Unknown merit weapon skill kind"
        );
        assert_eq!(
            check_row(&replaced(&war, 6, "durationTP")).unwrap_err(),
            "Unknown merit weapon skill TP axis"
        );
        // Out of range: an ordinal outside the reserved block, a WSC ratio above
        // the shared 1000 scale, an fTP below the 1000 TP minimum, a four-value
        // fTP and an accuracy bonus outside the shared roll.
        for ordinal in ["42029", "42036", "42040", "legacy"] {
            assert!(
                check_row(&replaced(&war, 4, ordinal)).is_err(),
                "{ordinal} must be outside the reserved block"
            );
        }
        assert_eq!(
            check_row(&replaced(&war, 8, "VIT9999")).unwrap_err(),
            "Merit weapon skill WSC out of range"
        );
        assert_eq!(
            check_row(&replaced(&war, 9, "fTP999")).unwrap_err(),
            "Merit weapon skill fTP out of range"
        );
        assert_eq!(
            check_row(&replaced(&war, 9, "fTP1000-1250-1500-1750")).unwrap_err(),
            "Invalid merit weapon skill fTP count"
        );
        let thf = fields(lines[5]);
        assert_eq!(
            check_row(&replaced(&thf, 10, "bonus0,120,20")).unwrap_err(),
            "Merit weapon skill accuracy bonus out of range"
        );
        // A coefficient, hit-count or axis mismatch is refused, not repaired.
        assert_eq!(
            check_row(&replaced(&war, 5, "hits1")).unwrap_err(),
            "Merit weapon skill hit count differs from source"
        );
        assert!(check_row(&replaced(&war, 5, "hits6")).is_err());
        assert_eq!(
            check_row(&replaced(&war, 9, "fTP1000-1250-1500")).unwrap_err(),
            "Merit weapon skill TP rule differs from source"
        );
        assert_eq!(
            check_row(&replaced(&war, 6, "accuracyTP")).unwrap_err(),
            "Merit weapon skill TP axis differs from source"
        );
        assert_eq!(
            check_row(&replaced(&war, 7, "STR250")).unwrap_err(),
            "Merit weapon skill WSC differs from source"
        );
        assert_eq!(
            check_row(&replaced(&thf, 9, "fTP1000-1500-1750")).unwrap_err(),
            "Merit weapon skill TP rule differs from source"
        );
        assert_eq!(
            check_row(&replaced(&thf, 10, "bonus0,0,0")).unwrap_err(),
            "Merit weapon skill accuracy rule differs from source"
        );
        // The header and the record line are strict too.
        let joined = lines.join("\n");
        assert!(parse(&format!("FFXI_MERIT_WEAPON_SKILLS 2\n{joined}\n")).is_err());
        assert!(parse(&format!("{joined}\n")).is_err());
        assert!(parse(&SOURCE.replace("in-memory-six-bits", "saved")).is_err());
        assert!(parse(&SOURCE.replace("record MWS1", "record MWS2")).is_err());
        assert!(parse(&SOURCE.replace("record MWS1", "policy MWS1")).is_err());
    }

    #[test]
    fn merit_weapon_skills_table_rejects_a_duplicate_a_gap_and_a_wrong_order() {
        let lines = source_rows();
        // A duplicate job replaces its neighbour and leaves the last row out.
        assert_eq!(
            parse(&SOURCE.replace(lines[1], lines[0])).unwrap_err(),
            "Duplicate merit weapon skill row"
        );
        // A gap: one row is missing.
        assert_eq!(
            parse(&SOURCE.replacen(lines[2], "", 1)).unwrap_err(),
            "Merit weapon skill table has a job gap"
        );
        // A surplus seventh row.
        assert_eq!(
            parse(&format!("{SOURCE}{}\n", lines[5])).unwrap_err(),
            "Merit weapon skill table has a surplus row"
        );
        // Right rows, wrong order.
        let swapped = SOURCE
            .replace(lines[0], "@@")
            .replace(lines[1], lines[0])
            .replace("@@", lines[1]);
        assert_eq!(
            parse(&swapped).unwrap_err(),
            "Merit weapon skill rows are out of job order"
        );
        // A row before the record line is refused.
        let before = SOURCE.replace(
            "record MWS1 revision1 one-row-per-job earned-not-granted authored-placeholders no-new-rng in-memory-six-bits\n",
            "",
        );
        assert_eq!(
            parse(&before).unwrap_err(),
            "Unknown merit weapon skill line"
        );
        assert_eq!(
            parse(&SOURCE.replace("skill merit war", "trait merit war")).unwrap_err(),
            "Unknown merit weapon skill line"
        );
    }

    #[test]
    fn merit_weapon_skills_station_step_spends_one_earned_merit_and_refuses_the_rest() {
        let warrior = career_at(Job::Warrior, LEVEL);
        let pack = adopted();
        let id = Id::MeritWarrior;
        // Unadopted: refused before any job or point question.
        assert_eq!(
            learn_reason(warrior, funded(3), Context::default(), Book::default(), id),
            Some("Adopt merit weapon skills at your home job station first")
        );
        // Wrong job: another job's main cannot take the Warrior row...
        assert_eq!(
            learn_reason(
                career_at(Job::Monk, LEVEL),
                funded(3),
                pack,
                Book::default(),
                id
            ),
            Some("Merit weapon skills belong to the main job at the earned level cap")
        );
        // ...and neither can a Warrior below the earned cap.
        assert_eq!(
            learn_reason(
                career_at(Job::Warrior, 50),
                funded(3),
                pack,
                Book::default(),
                id
            ),
            Some("Merit weapon skills belong to the main job at the earned level cap")
        );
        // No unspent point: refused, and nothing is learned.
        let mut empty = merits::Book::default();
        let mut book = Book::default();
        assert_eq!(
            learn_reason(warrior, empty, pack, book, id),
            Some("Not enough merit points")
        );
        assert!(learn(warrior, &mut empty, pack, &mut book, id).is_err());
        assert!(!book.learned(id));
        assert_eq!(empty.points(), 0);
        // The one point arrives: one point, one bit, and no group-2 row.
        let mut merits = funded(3);
        assert!(learn(warrior, &mut merits, pack, &mut book, id).unwrap());
        assert!(book.learned(id));
        assert_eq!(book.learned_count(), 1);
        assert_eq!(merits.points(), 2);
        assert_eq!(merits.spent(), 0, "no group-2 row was allocated");
        // A repeated step is refused and takes no second point.
        assert_eq!(
            learn_reason(warrior, merits, pack, book, id),
            Some("Merit weapon skill already learned")
        );
        assert!(learn(warrior, &mut merits, pack, &mut book, id).is_err());
        assert_eq!(merits.points(), 2);
        assert_eq!(book.learned_count(), 1);
        // An unlock or shipped row is not a merit row.
        assert_eq!(
            learn_reason(warrior, merits, pack, book, Id::QuestedGreatSword),
            Some("This weapon skill is not an earned merit row")
        );
        assert!(!book.learn(Id::QuestedGreatSword));
    }

    #[test]
    fn merit_weapon_skills_use_needs_the_pack_the_main_job_and_the_learned_bit() {
        let warrior = career_at(Job::Warrior, LEVEL);
        let id = Id::MeritWarrior;
        let mut book = Book::default();
        // Unadopted is named first, even for a row nothing has learned.
        assert_eq!(
            use_blocker(warrior, Context::default(), book, id),
            Some("Adopt merit weapon skills at your home job station first")
        );
        // Adopted but unlearned: the refusal names the earned step.
        assert_eq!(
            use_blocker(warrior, adopted(), book, id),
            Some("Spend an earned merit on this row at your home job station first")
        );
        assert!(book.learn(id));
        assert_eq!(use_blocker(warrior, adopted(), book, id), None);
        // Another job's row is that job's alone, and a lower cap refuses too.
        assert_eq!(
            use_blocker(warrior, adopted(), book, Id::MeritThief),
            Some("Merit weapon skills belong to the main job at the earned level cap")
        );
        assert_eq!(
            use_blocker(career_at(Job::Warrior, 50), adopted(), book, id),
            Some("Merit weapon skills belong to the main job at the earned level cap")
        );
        // A shipped or unlock row is never this gate's business.
        assert_eq!(
            use_blocker(warrior, Context::default(), book, Id::HardSlash),
            None
        );
    }

    #[test]
    fn merit_weapon_skills_record_round_trips_and_rejects_out_of_mask_or_future_bytes() {
        let id = Id::MeritRedMage;
        assert_eq!(Book::decode(&[0; RECORD_SIZE]).unwrap(), Book::default());
        let mut book = Book::default();
        assert!(book.learn(id));
        book.validate().unwrap();
        let bytes = book.encode();
        assert_eq!(&bytes[..4], b"MWS1");
        assert_eq!(Book::decode(&bytes).unwrap(), book);
        // Header, revision, identity and padding are bound.
        for at in [0, 4, 8, 17, RECORD_SIZE - 1] {
            let mut bad = bytes;
            bad[at] ^= 1;
            assert!(
                Book::decode(&bad).is_err(),
                "byte {at} must be source-bound"
            );
        }
        assert!(Book::decode(&bytes[..RECORD_SIZE - 1]).is_err());
        // A bit outside the six authored rows is not a valid record.
        let mut outside = bytes;
        outside[16] |= 0x80;
        assert!(Book::decode(&outside).is_err());
        assert_eq!(Book::default().learned_count(), 0);
    }

    #[test]
    fn merit_weapon_skills_definitions_feed_the_shared_damage_accuracy_and_tp_path() {
        let a = fighter();
        let d = fighter();
        for id in EVERY {
            // The authored definition resolves on the shared path at the shared
            // 1000 TP minimum.
            assert!(weapon_skills::hit_chance(id, TP, a, d) >= 20);
            assert!(weapon_skills::base_damage(id, 0, TP, a, d) > 0);
        }
        // The shared base/fTP stage computes the authored first tier:
        // (DMG 40 + fSTR 6 + WSC 46) before the authored fTP 1500.
        assert_eq!(
            weapon_skills::base_damage(Id::MeritWarrior, 0, TP, a, d),
            138
        );
        assert_eq!(definition(Id::MeritWarrior).hits, 2);
        assert_eq!(definition(Id::MeritThief).hits, 4);
        // The authored accuracy axis keeps its TP bonus on the shared roll,
        // read below the shared clamp so the authored bonus is what moves.
        let mut evasive = d;
        evasive.evasion = 200;
        assert_eq!(
            weapon_skills::hit_chance(Id::MeritThief, 3000, a, evasive)
                - weapon_skills::hit_chance(Id::MeritThief, TP, a, evasive),
            20
        );
        assert_eq!(
            weapon_skills::hit_chance(Id::MeritWhiteMage, 3000, a, evasive)
                - weapon_skills::hit_chance(Id::MeritWhiteMage, TP, a, evasive),
            20
        );
        assert_eq!(
            weapon_skills::hit_chance(Id::MeritWarrior, 3000, a, evasive),
            weapon_skills::hit_chance(Id::MeritWarrior, TP, a, evasive)
        );
    }
}
