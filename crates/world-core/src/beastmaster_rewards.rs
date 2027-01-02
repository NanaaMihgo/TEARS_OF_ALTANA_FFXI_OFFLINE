//! Earned BST claims and independent Group1/Group2 merit allocations.
pub use crate::artifact_chains::Piece;
use crate::{
    beastmaster::Merits,
    jobs::{Career, Job},
};
pub const MERIT_SOURCE: &str = include_str!("../content/campaign/beastmaster-merits.txt");
pub const RECORD_SIZE: usize = 64;
pub const MERIT_RANK_CAP: u8 = 5;
pub const MERIT_TOTAL_CAP: u8 = 10;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Merit {
    KillerEffects = 1,
    RewardRecast,
    CallBeastRecast,
    SicRecast,
    TameRecast,
    FeralHowl,
    KillerInstinct,
    BeastAffinity,
    BeastHealer,
}
impl Merit {
    pub const ALL: [Self; 9] = [
        Self::KillerEffects,
        Self::RewardRecast,
        Self::CallBeastRecast,
        Self::SicRecast,
        Self::TameRecast,
        Self::FeralHowl,
        Self::KillerInstinct,
        Self::BeastAffinity,
        Self::BeastHealer,
    ];
    pub const EVERY: [Self; 9] = Self::ALL;
    pub fn decode(n: u8) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|m| *m as u8 == n)
            .ok_or("Unknown Beastmaster merit".into())
    }
    pub fn group(self) -> u8 {
        if self as u8 <= 5 {
            1
        } else {
            2
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::KillerEffects => "killereffects",
            Self::RewardRecast => "rewardrecast",
            Self::CallBeastRecast => "callbeastrecast",
            Self::SicRecast => "sicrecast",
            Self::TameRecast => "tamerecast",
            Self::FeralHowl => "feralhowl",
            Self::KillerInstinct => "killerinstinct",
            Self::BeastAffinity => "beastaffinity",
            Self::BeastHealer => "beasthealer",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::KillerEffects => "Killer Effects",
            Self::RewardRecast => "Reward Recast",
            Self::CallBeastRecast => "Call Beast Recast",
            Self::SicRecast => "Sic Recast",
            Self::TameRecast => "Tame Recast",
            Self::FeralHowl => "Feral Howl",
            Self::KillerInstinct => "Killer Instinct",
            Self::BeastAffinity => "Beast Affinity",
            Self::BeastHealer => "Beast Healer",
        }
    }
    fn index(self) -> usize {
        self as usize - 1
    }
}
pub fn identity() -> u64 {
    crate::area::fingerprint(MERIT_SOURCE.as_bytes())
}
pub fn validate_definition() -> Result<(), String> {
    let mut lines = MERIT_SOURCE
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'));
    if lines.next() != Some("FFXI_BEASTMASTER_MERITS 1")
        || lines.next()
            != Some(
                "record BSW1 revision1 fixed64 earned-not-granted six-AF-nine-merits-quested-Axe",
            )
        || lines.next() != Some("category group1 BST row-cap5 total-cap10 cost1 level75")
        || lines.next() != Some("category group2 BST row-cap5 total-cap10 cost1 level75")
    {
        return Err("Unknown Beastmaster merit policy".into());
    }
    for m in Merit::EVERY {
        let row = format!(
            "merit {} {} {}",
            m.group(),
            m.key(),
            m.label().replace(' ', "_")
        );
        if lines.next() != Some(row.as_str()) {
            return Err("Beastmaster merit row mismatch".into());
        }
    }
    if !lines.eq([
 "policy shared-earned-pool staged-spend-and-respec independent-group-totals no-free-ranks",
 "policy verified-Mar2008-Reward-minus3seconds-per-rank other-G1-magnitudes-authored",
 "policy authored-G1-Killer-plus1percent CallBeast-minus10seconds SicReady-minus2seconds Tame-minus20seconds",
 "policy pre2012-FeralHowl-KillerInstinct900seconds extra-ranks-minus150seconds BeastAffinity-plus2cap max75 BeastHealer-plus1regen-per-rank",
 ]){return Err("Unknown Beastmaster merit effects".into());}
    Ok(())
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    claimed: u8,
    ranks: [u8; 9],
    quested_axe: bool,
}
impl Book {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn claimed(self, piece: Piece) -> bool {
        self.claimed & (1 << (piece as u8 - 1)) != 0
    }
    pub fn claim(&mut self, piece: Piece) -> bool {
        if self.claimed(piece) || piece != Piece::Weapon && !self.claimed(Piece::Weapon) {
            return false;
        }
        self.claimed |= 1 << (piece as u8 - 1);
        true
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
        self.ranks.into_iter().sum()
    }
    pub fn spent_group(self, group: u8) -> u8 {
        Merit::EVERY
            .into_iter()
            .filter(|m| m.group() == group)
            .map(|m| self.rank(m))
            .sum()
    }
    pub fn merits(self) -> Merits {
        Merits {
            killer_effects: self.ranks[0],
            reward_recast: self.ranks[1],
            call_beast_recast: self.ranks[2],
            sic_recast: self.ranks[3],
            tame_recast: self.ranks[4],
            feral_howl: self.ranks[5],
            killer_instinct: self.ranks[6],
            beast_affinity: self.ranks[7],
            beast_healer: self.ranks[8],
        }
    }
    pub fn validate(self) -> Result<(), String> {
        self.merits().validate()?;
        if self.claimed & !0x3f != 0 || self.claimed & !1 != 0 && !self.claimed(Piece::Weapon) {
            return Err("Invalid Beastmaster artifact claim progression".into());
        }
        Ok(())
    }
    pub fn spend(
        &mut self,
        c: Career,
        pool: &mut crate::merits::Book,
        row: Merit,
    ) -> Result<bool, String> {
        self.validate()?;
        earned(c)?;
        if self.rank(row) >= MERIT_RANK_CAP || self.spent_group(row.group()) >= MERIT_TOTAL_CAP {
            return Err("Beastmaster merit group is full".into());
        }
        let mut next = *self;
        let mut paid = *pool;
        paid.spend_point()?;
        next.ranks[row.index()] += 1;
        next.validate()?;
        *self = next;
        *pool = paid;
        Ok(true)
    }
    pub fn respec(&mut self, c: Career, pool: &mut crate::merits::Book) -> Result<u16, String> {
        self.validate()?;
        earned(c)?;
        let count = u16::from(self.spent());
        let mut paid = *pool;
        paid.refund_points(u32::from(count))?;
        self.ranks = [0; 9];
        *pool = paid;
        Ok(count)
    }
    pub fn quested_weapon_skill(self) -> bool {
        self.quested_axe
    }
    pub fn learn_quested_weapon_skill(&mut self, c: Career, skill: u16) -> Result<bool, String> {
        self.validate()?;
        earned(c)?;
        if skill < 250 {
            return Err("Earn Axe skill 250 before the quested weapon skill".into());
        }
        if self.quested_axe {
            return Ok(false);
        }
        self.quested_axe = true;
        Ok(true)
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"BSW1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16] = self.claimed;
        b[17..26].copy_from_slice(&self.ranks);
        b[26] = u8::from(self.quested_axe);
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown BSW1 extent".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"BSW1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[26] > 1
        {
            return Err("Unknown BSW1 policy or flags".into());
        }
        let book = Self {
            claimed: b[16],
            ranks: b[17..26].try_into().unwrap(),
            quested_axe: b[26] != 0,
        };
        book.validate()?;
        if book.encode() != b {
            return Err("Noncanonical BSW1 padding".into());
        }
        Ok(book)
    }
}
fn earned(c: Career) -> Result<(), String> {
    if c.main() == Some(Job::Beastmaster) && crate::melee_skills::career_level(c) >= 75 {
        Ok(())
    } else {
        Err("Beastmaster merits and quested Axe require earned main BST 75".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn career(job: Job, level: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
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
    #[test]
    fn beastmaster_merit_groups_pay_twenty_real_points_atomically_and_respec_only_their_ranks() {
        validate_definition().unwrap();
        let c = career(Job::Beastmaster, 75);
        let mut book = Book::default();
        let mut pool = crate::merits::Book::default();
        pool.earn(200_000);
        let before = (book, pool);
        assert!(book
            .spend(
                career(Job::Beastmaster, 74),
                &mut pool,
                Merit::KillerEffects
            )
            .is_err());
        assert_eq!((book, pool), before);
        assert!(book
            .spend(career(Job::Warrior, 75), &mut pool, Merit::KillerEffects)
            .is_err());
        assert_eq!((book, pool), before);
        for row in [
            Merit::KillerEffects,
            Merit::RewardRecast,
            Merit::FeralHowl,
            Merit::KillerInstinct,
        ] {
            for _ in 0..5 {
                book.spend(c, &mut pool, row).unwrap();
            }
        }
        assert_eq!(
            (
                book.spent_group(1),
                book.spent_group(2),
                book.spent(),
                pool.points()
            ),
            (10, 10, 20, 0)
        );
        let before = (book, pool);
        assert!(book.spend(c, &mut pool, Merit::CallBeastRecast).is_err());
        assert_eq!((book, pool), before);
        assert!(book.spend(c, &mut pool, Merit::BeastAffinity).is_err());
        assert_eq!((book, pool), before);
        assert!(book.claim(Piece::Weapon));
        assert!(book.learn_quested_weapon_skill(c, 250).unwrap());
        assert_eq!(Book::decode(&book.encode()).unwrap(), book);
        assert_eq!(book.respec(c, &mut pool).unwrap(), 20);
        assert_eq!(pool.points(), 20);
        assert_eq!(book.spent(), 0);
        assert!(book.claimed(Piece::Weapon));
        assert!(book.quested_weapon_skill());
    }
    #[test]
    fn beastmaster_claims_and_quested_axe_are_earned_flags_with_canonical_codecs() {
        let mut book = Book::default();
        assert_eq!(book.encode(), [0; RECORD_SIZE]);
        assert_eq!(Book::decode(&[0; RECORD_SIZE]).unwrap(), book);
        assert!(!book.claim(Piece::Head));
        assert!(!book.used());
        assert!(book.claim(Piece::Weapon));
        assert!(!book.claim(Piece::Weapon));
        for piece in Piece::EVERY {
            if piece != Piece::Weapon {
                assert!(book.claim(piece));
            }
        }
        let c = career(Job::Beastmaster, 75);
        let before = book;
        assert!(book.learn_quested_weapon_skill(c, 249).is_err());
        assert_eq!(book, before);
        assert!(book
            .learn_quested_weapon_skill(career(Job::Warrior, 75), 250)
            .is_err());
        assert_eq!(book, before);
        assert!(book.learn_quested_weapon_skill(c, 250).unwrap());
        assert!(!book.learn_quested_weapon_skill(c, 250).unwrap());
        let bytes = book.encode();
        assert_eq!(Book::decode(&bytes).unwrap(), book);
        for at in [4, 8, 16, 17, 26, 27, 63] {
            let mut bad = bytes;
            bad[at] ^= 0x80;
            assert!(Book::decode(&bad).is_err(), "accepted BSW byte{at}");
        }
        let mut bad = bytes;
        bad[17..22].copy_from_slice(&[5, 5, 1, 0, 0]);
        assert!(Book::decode(&bad).is_err());
        let mut bad = bytes;
        bad[22..26].copy_from_slice(&[5, 5, 1, 0]);
        assert!(Book::decode(&bad).is_err());
    }
}
