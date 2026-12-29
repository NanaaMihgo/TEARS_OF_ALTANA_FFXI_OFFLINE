//! Standalone Bard knowledge, authored skill progression and earned merit sinks.
//! BKN1 has no live authority/save integration yet. Domain learning is not paid
//! acquisition, and allocations do not execute any song or ability effect.
use crate::{
    bard_catalog::{self as catalog, InstrumentKind, Learning, MeritSong, SongId},
    jobs::{Career, Job},
    merits,
};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/bard-knowledge.txt");
pub const RECORD_SIZE: usize = 96;
pub const MAX_PROFICIENCY: u16 = 2250;
pub const MERIT_RANK_CAP: u8 = 5;
pub const MERIT_GROUP_CAP: u8 = 10;
const MAGIC: &[u8; 8] = b"FFXIBKN1";
const NATIVE_DICTIONARY: [u16; 78] = [
    368, 369, 370, 371, 372, 373, 376, 378, 379, 380, 381, 382, 386, 387, 389, 390, 391, 392, 394,
    395, 396, 397, 399, 400, 401, 402, 403, 404, 405, 406, 408, 409, 410, 412, 414, 415, 419, 420,
    421, 422, 424, 425, 426, 427, 428, 429, 430, 431, 432, 433, 434, 435, 436, 437, 438, 439, 440,
    441, 442, 443, 444, 445, 454, 455, 456, 457, 458, 459, 460, 461, 462, 463, 464, 465, 466, 467,
    468, 469,
];
const ORDINARY_MASK: [u64; 2] = [u64::MAX, (1 << 12) - 1];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skill {
    Singing,
    Wind,
    String,
}
impl Skill {
    pub const ALL: [Self; 3] = [Self::Singing, Self::Wind, Self::String];
    fn index(self) -> usize {
        match self {
            Self::Singing => 0,
            Self::Wind => 1,
            Self::String => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Merit {
    LullabyRecast,
    FinaleRecast,
    MinneEffect,
    MinuetEffect,
    MadrigalEffect,
    Nightingale,
    Troubadour,
    FoeSirvente,
    AdventurersDirge,
}
impl Merit {
    pub const ALL: [Self; 9] = [
        Self::LullabyRecast,
        Self::FinaleRecast,
        Self::MinneEffect,
        Self::MinuetEffect,
        Self::MadrigalEffect,
        Self::Nightingale,
        Self::Troubadour,
        Self::FoeSirvente,
        Self::AdventurersDirge,
    ];
    fn index(self) -> usize {
        Self::ALL.iter().position(|row| *row == self).unwrap()
    }
    pub fn group(self) -> u8 {
        if self.index() < 5 {
            1
        } else {
            2
        }
    }
}

pub fn identity() -> u64 {
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| {
        crate::area::fingerprint(
            &[
                b"bard-knowledge-independent-v1\0".as_slice(),
                SOURCE.as_bytes(),
            ]
            .concat(),
        )
    })
}

pub fn validate_definition() -> Result<(), String> {
    catalog::validate_definition()?;
    let lines: Vec<_> = SOURCE.lines().collect();
    let dictionary = format!(
        "songs {}",
        NATIVE_DICTIONARY
            .iter()
            .map(u16::to_string)
            .collect::<Vec<_>>()
            .join(" ")
    );
    let expected = [
        "FFXI_BARD_KNOWLEDGE 1",
        "record BKN1 revision1 fixed96 independent-not-live zero-unadopted",
        "dictionary native-index-order-frozen never-insert-or-reorder",
        dictionary.as_str(),
        "learning ordinary-scroll-bits0-75 merit468-469-derived-no-learned-bits",
        "skills Singing Wind String",
        "policy skills-authored cap-three-per-effective-level maximum225 stored-tenths award-one-tenth-per-resolved-song",
        "policy main-bard singing-and-captured-instrument support-bard-voice-only raw-retained-across-job-changes",
        "merits LullabyRecast FinaleRecast MinneEffect MinuetEffect MadrigalEffect Nightingale Troubadour FoeSirvente AdventurersDirge",
        "policy merits-authored group1-first5 group2-last4 row-cap5 group-cap10 cost1 earned-main-bard75",
        "policy transactions clone-check-commit exact-refund-or-atomic-refusal preserve-ordinary-knowledge-and-skills",
        "policy no-adoption-or-learning-skill-gain no-runtime-effects no-casting-or-acquisition-or-job-admission-claim",
    ];
    if lines != expected
        || SongId::ALL.iter().enumerate().any(|(i, song)| {
            song.native() != NATIVE_DICTIONARY[i]
                || song.index() != i
                || matches!(catalog::definition(*song).learning, Learning::Scroll) != (i < 76)
        })
    {
        return Err("Unknown Bard knowledge dictionary or policy".into());
    }
    Ok(())
}

/// Effective earned main/support level. A gated job's domain metadata does not
/// bypass ordinary selection; the caller supplies an already valid Career.
pub fn effective_level(career: Career) -> u8 {
    let Ok(rules) = crate::job_content::rules_for(career) else {
        return 0;
    };
    if career.validate(rules).is_err() {
        return 0;
    }
    if career.main() == Some(Job::Bard) {
        return career.progress(Job::Bard, rules).map_or(0, |p| p.level);
    }
    match career.support_level_for_selected(rules) {
        Ok(Some((Job::Bard, level))) => level,
        _ => 0,
    }
}
fn projected(raw: u16, level: u8, main_bard: bool, skill: Skill) -> u16 {
    if !main_bard && skill != Skill::Singing {
        return 0;
    }
    raw.min(u16::from(level).saturating_mul(30).min(MAX_PROFICIENCY))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    adopted: bool,
    learned: [u64; 2],
    proficiencies: [u16; 3],
    ranks: [u8; 9],
}
impl Book {
    pub fn adopted(self) -> bool {
        self.adopted
    }
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn adopt(&mut self) -> bool {
        let changed = !self.adopted;
        self.adopted = true;
        changed
    }
    pub fn knows(self, song: SongId) -> bool {
        if !self.adopted {
            return false;
        }
        match catalog::definition(song).learning {
            Learning::Merit(MeritSong::FoeSirvente) => self.rank(Merit::FoeSirvente) > 0,
            Learning::Merit(MeritSong::AdventurersDirge) => self.rank(Merit::AdventurersDirge) > 0,
            Learning::Scroll => self.learned[song.index() / 64] & (1 << (song.index() % 64)) != 0,
        }
    }
    pub fn learn(&mut self, song: SongId) -> Result<bool, String> {
        self.validate()?;
        if !self.adopted {
            return Err("Adopt Bard knowledge before learning".into());
        }
        if !matches!(catalog::definition(song).learning, Learning::Scroll) {
            return Err("This song requires its earned Bard merit allocation".into());
        }
        if self.knows(song) {
            return Ok(false);
        }
        self.learned[song.index() / 64] |= 1 << (song.index() % 64);
        Ok(true)
    }
    pub fn raw(self, skill: Skill) -> u16 {
        self.proficiencies[skill.index()]
    }
    /// Effective proficiency in tenths, like raw():2250 means225 whole points.
    /// Runtime consumers must convert units explicitly, never treat this as2250
    /// whole skill points. No live casting consumer exists in this phase.
    pub fn effective(self, career: Career, skill: Skill) -> u16 {
        if !self.adopted {
            return 0;
        }
        projected(
            self.raw(skill),
            effective_level(career),
            career.main() == Some(Job::Bard),
            skill,
        )
    }
    /// Trusted completed-cast callback only. No cast, target, payment or
    /// duplicate-resolution receipt is manufactured or authenticated here.
    pub fn award_successful_song(
        &mut self,
        career: Career,
        instrument: Option<InstrumentKind>,
    ) -> Result<bool, String> {
        self.validate()?;
        if !self.adopted {
            return Err("Adopt Bard knowledge before skill progression".into());
        }
        career.validate(crate::job_content::rules_for(career)?)?;
        let level = effective_level(career);
        if level == 0 {
            return Err("Song progression requires an effective earned Bard level".into());
        }
        let cap = u16::from(level).saturating_mul(30).min(MAX_PROFICIENCY);
        let mut next = *self;
        let mut award = |skill: Skill| {
            let value = &mut next.proficiencies[skill.index()];
            if *value < cap {
                *value += 1;
            }
        };
        award(Skill::Singing);
        if career.main() == Some(Job::Bard) {
            match instrument {
                Some(InstrumentKind::Wind) => award(Skill::Wind),
                Some(InstrumentKind::String) => award(Skill::String),
                None => {}
            }
        }
        next.validate()?;
        let changed = next != *self;
        *self = next;
        Ok(changed)
    }
    pub fn rank(self, row: Merit) -> u8 {
        self.ranks[row.index()]
    }
    /// re794: the retail merit ranks drive this row once retail merits are
    /// active (`authority::retail_merit_actions::project`).
    pub fn set_merit_rank(&mut self, row: Merit, rank: u8) {
        self.ranks[row.index()] = rank.min(5);
    }
    pub fn spent_group(self, group: u8) -> u8 {
        Merit::ALL
            .into_iter()
            .filter(|r| r.group() == group)
            .map(|r| self.rank(r))
            .sum()
    }
    fn spent(self) -> u16 {
        self.ranks.into_iter().map(u16::from).sum()
    }
    fn merit_ready(self, career: Career, pool: merits::Book) -> Result<(), String> {
        self.validate()?;
        pool.validate()?;
        let rules = crate::job_content::rules_for(career)?;
        career.validate(rules)?;
        if !self.adopted
            || career.main() != Some(Job::Bard)
            || rules.level_cap() < merits::LEVEL
            || crate::melee_skills::career_level(career) < merits::LEVEL
        {
            return Err("Bard merits require adopted knowledge and earned main Bard75".into());
        }
        if u64::from(self.spent()) + u64::from(pool.points()) + u64::from(pool.spent())
            > u64::from(pool.earned())
        {
            return Err("Bard allocations exceed the earned merit pool".into());
        }
        Ok(())
    }
    pub fn spend(
        &mut self,
        career: Career,
        pool: &mut merits::Book,
        row: Merit,
    ) -> Result<bool, String> {
        self.merit_ready(career, *pool)?;
        if self.rank(row) >= MERIT_RANK_CAP || self.spent_group(row.group()) >= MERIT_GROUP_CAP {
            return Err("Bard merit row or group is full".into());
        }
        let mut next = *self;
        let mut next_pool = *pool;
        next_pool.spend_point()?;
        next.ranks[row.index()] += 1;
        next.merit_ready(career, next_pool)?;
        *self = next;
        *pool = next_pool;
        Ok(true)
    }
    pub fn respec(&mut self, career: Career, pool: &mut merits::Book) -> Result<u16, String> {
        self.merit_ready(career, *pool)?;
        let count = self.spent();
        if u32::from(count) > merits::POOL_CAP - pool.points() {
            return Err("Make room in the merit pool for an exact Bard refund".into());
        }
        let mut next = *self;
        let mut next_pool = *pool;
        if next_pool.refund_points(u32::from(count))? != u32::from(count) {
            return Err("Bard merit refund differs from its allocation".into());
        }
        next.ranks = [0; 9];
        next.merit_ready(career, next_pool)?;
        *self = next;
        *pool = next_pool;
        Ok(count)
    }
    pub fn validate(self) -> Result<(), String> {
        validate_definition()?;
        if !self.adopted {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Unadopted Bard record contains earned state".into())
            };
        }
        if self
            .learned
            .into_iter()
            .zip(ORDINARY_MASK)
            .any(|(value, mask)| value & !mask != 0)
            || self.proficiencies.into_iter().any(|v| v > MAX_PROFICIENCY)
            || self.ranks.into_iter().any(|v| v > MERIT_RANK_CAP)
            || self.spent_group(1) > MERIT_GROUP_CAP
            || self.spent_group(2) > MERIT_GROUP_CAP
        {
            return Err("Invalid Bard knowledge, proficiency or merit allocation".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut bytes = [0; RECORD_SIZE];
        if !self.used() {
            return bytes;
        }
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&u32::from(self.adopted).to_le_bytes());
        bytes[16..24].copy_from_slice(&identity().to_le_bytes());
        for (i, value) in self.learned.into_iter().enumerate() {
            bytes[32 + i * 8..40 + i * 8].copy_from_slice(&value.to_le_bytes());
        }
        for (i, value) in self.proficiencies.into_iter().enumerate() {
            bytes[48 + i * 2..50 + i * 2].copy_from_slice(&value.to_le_bytes());
        }
        bytes[54..63].copy_from_slice(&self.ranks);
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Unknown Bard knowledge extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        if &bytes[..8] != MAGIC
            || bytes[8..12] != 1u32.to_le_bytes()
            || bytes[12..16] != 1u32.to_le_bytes()
            || bytes[16..24] != identity().to_le_bytes()
            || bytes[24..32]
                .iter()
                .chain(bytes[63..].iter())
                .any(|b| *b != 0)
        {
            return Err("Unknown or noncanonical Bard knowledge record".into());
        }
        let book = Self {
            adopted: true,
            learned: std::array::from_fn(|i| {
                u64::from_le_bytes(bytes[32 + i * 8..40 + i * 8].try_into().unwrap())
            }),
            proficiencies: std::array::from_fn(|i| {
                u16::from_le_bytes(bytes[48 + i * 2..50 + i * 2].try_into().unwrap())
            }),
            ranks: bytes[54..63].try_into().unwrap(),
        };
        book.validate()?;
        if book.encode() != bytes {
            return Err("Noncanonical Bard knowledge encoding".into());
        }
        Ok(book)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{campaign::Campaign, jobs::ChangeContext};

    fn song(native: u16) -> SongId {
        SongId::new(native).unwrap()
    }
    fn context() -> ChangeContext {
        ChangeContext {
            alive: true,
            at_job_change_location: true,
            ..Default::default()
        }
    }
    fn career(job: Job, level: u8, cap: u8) -> Career {
        // Analytical domain eligibility through typed career/cap methods; no
        // production gate, job byte, saved header or quest outcome is patched.
        let mut career = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
        if cap >= 55 {
            career.unlock_first_limit_break().unwrap();
        }
        if cap >= 60 {
            career.unlock_mountains().unwrap();
        }
        if cap >= 65 {
            career.unlock_crests().unwrap();
        }
        if cap >= 70 {
            career.unlock_clouds().unwrap();
        }
        if cap >= 75 {
            career.unlock_stars().unwrap();
        }
        let rules = crate::job_content::rules_for(career).unwrap();
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(level)
                    .unwrap(),
                rules,
            )
            .unwrap();
        career
    }
    fn earned_pool(career: &mut Career, count: u32) -> merits::Book {
        let rules = crate::job_content::rules_for(*career).unwrap();
        let (credited, excess) = career
            .award_with_merit(count * merits::POINTS_PER_EXCESS, rules)
            .unwrap();
        assert_eq!(credited, 0);
        assert!(merits::earning(*career, rules));
        let mut pool = merits::Book::default();
        assert_eq!(pool.earn(excess), count);
        pool
    }

    #[test]
    fn bard_knowledge_zero_adoption_and_dictionary_learning_do_not_grant_skills_or_merits() {
        validate_definition().unwrap();
        let mut book = Book::default();
        assert_eq!(book.encode(), [0; RECORD_SIZE]);
        assert_eq!(Book::decode(&[0; RECORD_SIZE]).unwrap(), book);
        assert!(!book.used());
        assert!(book.learn(song(368)).is_err());
        assert_eq!(book, Book::default());
        assert!(book.adopt());
        assert!(!book.adopt());
        assert!(book.used());
        for id in SongId::ALL {
            if matches!(catalog::definition(id).learning, Learning::Scroll) {
                assert!(book.learn(id).unwrap());
                let once = book;
                assert!(!book.learn(id).unwrap());
                assert_eq!(book, once);
                assert!(book.knows(id));
            } else {
                let before = book;
                assert!(book.learn(id).is_err());
                assert_eq!(book, before);
                assert!(!book.knows(id));
            }
        }
        assert_eq!(book.learned, ORDINARY_MASK);
        assert_eq!(book.proficiencies, [0; 3]);
        assert_eq!(book.ranks, [0; 9]);
        assert_eq!(Book::decode(&book.encode()).unwrap(), book);
        for native in [0, 367, 374, 375, 407, 416, 470, u16::MAX] {
            assert!(SongId::new(native).is_none());
        }
    }

    #[test]
    fn bard_knowledge_codec_refuses_unknown_layout_reserved_bits_and_impossible_allocations() {
        let mut book = Book::default();
        book.adopt();
        book.learn(song(368)).unwrap();
        let bytes = book.encode();
        for at in (0..24).chain(24..32).chain(63..96) {
            let mut bad = bytes;
            bad[at] ^= 0x80;
            assert!(Book::decode(&bad).is_err(), "header/reserved offset {at}");
        }
        for bit in 12..64 {
            let mut bad = bytes;
            let word = (1u64 << bit).to_le_bytes();
            bad[40..48].copy_from_slice(&word);
            assert!(Book::decode(&bad).is_err(), "unused/merit bit {bit}");
        }
        for skill in 0..3 {
            let mut bad = bytes;
            bad[48 + skill * 2..50 + skill * 2]
                .copy_from_slice(&(MAX_PROFICIENCY + 1).to_le_bytes());
            assert!(Book::decode(&bad).is_err());
        }
        for row in 0..9 {
            let mut bad = bytes;
            bad[54 + row] = 6;
            assert!(Book::decode(&bad).is_err());
        }
        for start in [54, 59] {
            let mut bad = bytes;
            bad[start..start + 3].copy_from_slice(&[5, 5, 1]);
            assert!(Book::decode(&bad).is_err(), "group overflow {start}");
        }
        let mut unadopted = bytes;
        unadopted[12..16].fill(0);
        assert!(Book::decode(&unadopted).is_err());
        assert!(Book::decode(&bytes[..RECORD_SIZE - 1]).is_err());
        assert!(Book::decode(&[0; RECORD_SIZE + 1]).is_err());
    }

    #[test]
    fn bard_knowledge_completed_song_awards_only_voice_and_captured_instrument_without_learning() {
        let mut career = career(Job::Bard, 1, 50);
        let mut book = Book::default();
        assert!(book.award_successful_song(career, None).is_err());
        book.adopt();
        assert!(book.award_successful_song(career, None).unwrap());
        assert_eq!(book.proficiencies, [1, 0, 0]);
        assert!(book
            .award_successful_song(career, Some(InstrumentKind::Wind))
            .unwrap());
        assert_eq!(book.proficiencies, [2, 1, 0]);
        assert!(book
            .award_successful_song(career, Some(InstrumentKind::String))
            .unwrap());
        assert_eq!(book.proficiencies, [3, 1, 1]);
        for _ in 0..40 {
            book.award_successful_song(career, Some(InstrumentKind::Wind))
                .unwrap();
        }
        assert_eq!(book.proficiencies, [30, 30, 1]);
        assert!(!book
            .award_successful_song(career, Some(InstrumentKind::Wind))
            .unwrap());
        assert_eq!(book.learned, [0; 2]);
        let before = book;
        career
            .change_main(
                Job::Warrior,
                context(),
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        assert!(book.award_successful_song(career, None).is_err());
        assert_eq!(book, before);
        for skill in Skill::ALL {
            assert_eq!(book.effective(career, skill), 0);
        }
        career
            .change_main(
                Job::Bard,
                context(),
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        assert_eq!(book.effective(career, Skill::Wind), 30);
        assert_eq!(Book::decode(&book.encode()).unwrap(), before);
    }

    #[test]
    fn bard_knowledge_effective_cap_preserves_raw_and_support_projection_is_voice_only() {
        let book = Book {
            adopted: true,
            proficiencies: [2250; 3],
            ..Default::default()
        };
        for (level, cap) in [(1, 30), (37, 1110), (75, 2250)] {
            let bard = career(Job::Bard, level, 75);
            assert_eq!(effective_level(bard), level);
            for skill in Skill::ALL {
                assert_eq!(book.effective(bard, skill), cap);
                assert_eq!(book.raw(skill), 2250);
            }
        }
        // A selected support Bard cannot be admitted while the production gate
        // remains closed. Test the pure recipient projection without bypassing
        // that gate or forging a Career support byte.
        let level = crate::support_job::effective_level(75, 75);
        assert_eq!(level, 75);
        assert_eq!(projected(2250, level, false, Skill::Singing), 2250);
        assert_eq!(projected(2250, 37, false, Skill::Singing), 1110);
        assert_eq!(projected(2250, level, false, Skill::Wind), 0);
        assert_eq!(projected(2250, level, false, Skill::String), 0);
        assert_eq!(projected(2250, 0, false, Skill::Singing), 0);
        assert_eq!(Book::decode(&book.encode()).unwrap(), book);
    }

    #[test]
    fn bard_knowledge_earned_merits_groups_permissions_and_exact_respec_preserve_other_progress() {
        let mut career = career(Job::Bard, 75, 75);
        let mut pool = earned_pool(&mut career, 30);
        let earned = pool.earned();
        let mut book = Book::default();
        book.adopt();
        book.learn(song(368)).unwrap();
        book.award_successful_song(career, Some(InstrumentKind::String))
            .unwrap();
        for row in [
            Merit::LullabyRecast,
            Merit::FinaleRecast,
            Merit::FoeSirvente,
            Merit::AdventurersDirge,
        ] {
            for _ in 0..5 {
                assert!(book.spend(career, &mut pool, row).unwrap());
            }
        }
        assert_eq!(
            (book.spent_group(1), book.spent_group(2), pool.points()),
            (10, 10, 10)
        );
        assert!(book.knows(song(468)) && book.knows(song(469)));
        assert_eq!(book.learned[1] & ((1 << 12) | (1 << 13)), 0);
        for row in [Merit::LullabyRecast, Merit::MinneEffect, Merit::Nightingale] {
            let before = (book, pool);
            assert!(book.spend(career, &mut pool, row).is_err());
            assert_eq!((book, pool), before);
        }
        assert_eq!(Book::decode(&book.encode()).unwrap(), book);
        let learned = book.learned;
        let skills = book.proficiencies;
        assert_eq!(book.respec(career, &mut pool).unwrap(), 20);
        assert_eq!((pool.points(), pool.earned()), (30, earned));
        assert!(!book.knows(song(468)) && !book.knows(song(469)));
        assert_eq!((book.learned, book.proficiencies), (learned, skills));
        assert!(book.knows(song(368)));
        let before = (book, pool);
        assert_eq!(book.respec(career, &mut pool).unwrap(), 0);
        assert_eq!((book, pool), before);
    }

    #[test]
    fn bard_knowledge_wrong_job_level_unadopted_empty_pool_and_full_refund_refuse_atomically() {
        let mut bard = career(Job::Bard, 75, 75);
        let mut pool = earned_pool(&mut bard, 1);
        let mut book = Book::default();
        let before = (book, pool);
        assert!(book.spend(bard, &mut pool, Merit::FoeSirvente).is_err());
        assert_eq!((book, pool), before);
        book.adopt();
        for invalid in [
            career(Job::Warrior, 75, 75),
            career(Job::Bard, 74, 75),
            career(Job::Bard, 70, 70),
        ] {
            let before = (book, pool);
            assert!(book.spend(invalid, &mut pool, Merit::FoeSirvente).is_err());
            assert!(book.respec(invalid, &mut pool).is_err());
            assert_eq!((book, pool), before);
        }
        book.spend(bard, &mut pool, Merit::FoeSirvente).unwrap();
        let before = (book, pool);
        assert!(book.spend(bard, &mut pool, Merit::Nightingale).is_err());
        assert_eq!((book, pool), before);
        let (_, excess) = bard
            .award_with_merit(
                30 * merits::POINTS_PER_EXCESS,
                crate::job_content::rules_for(bard).unwrap(),
            )
            .unwrap();
        assert_eq!(pool.earn(excess), 30);
        assert_eq!(pool.points(), merits::POOL_CAP);
        let before = (book, pool);
        assert!(book.respec(bard, &mut pool).is_err());
        assert_eq!(
            (book, pool),
            before,
            "no clipped refund or erased permission"
        );
        assert!(book.knows(song(468)));
        let mut underfunded = merits::Book::default();
        let before = (book, underfunded);
        assert!(book.respec(bard, &mut underfunded).is_err());
        assert_eq!((book, underfunded), before);
    }
}
