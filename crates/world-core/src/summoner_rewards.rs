//! Earned SMN claims and independent Group1/Group2 merit allocations.
pub use crate::artifact_chains::Piece;
use crate::{
    jobs::{Career, Job},
    summoner::Merits,
};
pub const MERIT_SOURCE: &str = include_str!("../content/campaign/summoner-merits.txt");
pub const RECORD_SIZE: usize = 64;
pub const MERIT_RANK_CAP: u8 = 5;
pub const MERIT_TOTAL_CAP: u8 = 10;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Merit {
    PhysicalAccuracy = 1,
    PhysicalAttack,
    MagicAccuracy,
    MagicAttack,
    CastTime,
    MeteorStrike,
    HeavenlyStrike,
    WindBlade,
    Geocrush,
    Thunderstorm,
    GrandFall,
}
impl Merit {
    pub const ALL: [Self; 11] = [
        Self::PhysicalAccuracy,
        Self::PhysicalAttack,
        Self::MagicAccuracy,
        Self::MagicAttack,
        Self::CastTime,
        Self::MeteorStrike,
        Self::HeavenlyStrike,
        Self::WindBlade,
        Self::Geocrush,
        Self::Thunderstorm,
        Self::GrandFall,
    ];
    pub const EVERY: [Self; 11] = Self::ALL;
    pub fn decode(n: u8) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|m| *m as u8 == n)
            .ok_or("Unknown Summoner merit".into())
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
            Self::PhysicalAccuracy => "physicalaccuracy",
            Self::PhysicalAttack => "physicalattack",
            Self::MagicAccuracy => "magicaccuracy",
            Self::MagicAttack => "magicattack",
            Self::CastTime => "casttime",
            Self::MeteorStrike => "meteorstrike",
            Self::HeavenlyStrike => "heavenlystrike",
            Self::WindBlade => "windblade",
            Self::Geocrush => "geocrush",
            Self::Thunderstorm => "thunderstorm",
            Self::GrandFall => "grandfall",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::PhysicalAccuracy => "Avatar Physical Accuracy",
            Self::PhysicalAttack => "Avatar Physical Attack",
            Self::MagicAccuracy => "Avatar Magic Accuracy",
            Self::MagicAttack => "Avatar Magic Attack",
            Self::CastTime => "Summoning Cast Time",
            Self::MeteorStrike => "Meteor Strike",
            Self::HeavenlyStrike => "Heavenly Strike",
            Self::WindBlade => "Wind Blade",
            Self::Geocrush => "Geocrush",
            Self::Thunderstorm => "Thunderstorm",
            Self::GrandFall => "Grand Fall",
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
    if lines.next() != Some("FFXI_SUMMONER_MERITS 1")
        || lines.next()
            != Some(
                "record SNW1 revision1 fixed64 earned-not-granted six-AF-eleven-merits-nineteen-summons-quested-Staff",
            )
        || lines.next() != Some("category group1 SMN row-cap5 total-cap10 cost1 level75")
        || lines.next() != Some("category group2 SMN row-cap5 total-cap10 cost1 level75")
    {
        return Err("Unknown Summoner merit policy".into());
    }
    for m in Merit::EVERY {
        let row = format!(
            "merit {} {} {}",
            m.group(),
            m.key(),
            m.label().replace(' ', "_")
        );
        if lines.next() != Some(row.as_str()) {
            return Err("Summoner merit row mismatch".into());
        }
    }
    if !lines.eq([
        "policy shared-earned-pool staged-spend-and-respec independent-group-totals no-free-ranks authored-cost1",
        "policy G1-fixed-effects-SMN1 physical-accuracy physical-attack magic-accuracy magic-attack summoning-cast-time",
        "policy G2-six-primal-pacts rank1-unlocks later-ranks-improve-matching-pact no-free-astral-pacts",
    ]) { return Err("Unknown Summoner merit effects".into()); }
    Ok(())
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    claimed: u8,
    ranks: [u8; 11],
    quested_staff: bool,
    learned: u32,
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
            physical_accuracy: self.ranks[0],
            physical_attack: self.ranks[1],
            magic_accuracy: self.ranks[2],
            magic_attack: self.ranks[3],
            cast_time: self.ranks[4],
            meteor_strike: self.ranks[5],
            heavenly_strike: self.ranks[6],
            wind_blade: self.ranks[7],
            geocrush: self.ranks[8],
            thunderstorm: self.ranks[9],
            grand_fall: self.ranks[10],
        }
    }
    pub fn learned(self, summon: crate::summoner::Summon) -> bool {
        self.learned & (1u32 << summon as u8) != 0
    }
    pub fn has_summon(self, summon: crate::summoner::Summon) -> bool {
        self.learned(summon)
    }
    pub fn learned_spell(self, spell: u16) -> bool {
        (288..=306).contains(&spell) && self.learned & (1u32 << (spell - 288)) != 0
    }
    /// Trusted acquisition consumer supplies actual source/payment evidence.
    pub fn learn(&mut self, summon: crate::summoner::Summon) -> bool {
        if self.learned(summon) {
            false
        } else {
            self.learned |= 1u32 << summon as u8;
            true
        }
    }
    pub fn validate(self) -> Result<(), String> {
        self.merits().validate()?;
        if self.learned & !0x7ffff != 0
            || self.claimed & !0x3f != 0
            || self.claimed & !1 != 0 && !self.claimed(Piece::Weapon)
        {
            return Err("Invalid Summoner artifact claim progression".into());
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
            return Err("Summoner merit group is full".into());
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
        self.ranks = [0; 11];
        *pool = paid;
        Ok(count)
    }
    pub fn quested_weapon_skill(self) -> bool {
        self.quested_staff
    }
    pub fn learn_quested_weapon_skill(&mut self, c: Career, skill: u16) -> Result<bool, String> {
        self.validate()?;
        earned(c)?;
        if skill < 230 {
            return Err("Earn Staff skill 230 before the quested weapon skill".into());
        }
        if self.quested_staff {
            return Ok(false);
        }
        self.quested_staff = true;
        Ok(true)
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"SNW1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16] = self.claimed;
        b[17..28].copy_from_slice(&self.ranks);
        b[32] = u8::from(self.quested_staff);
        b[28..32].copy_from_slice(&self.learned.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown SNW1 extent".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"SNW1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[32] > 1
        {
            return Err("Unknown SNW1 policy or flags".into());
        }
        let book = Self {
            claimed: b[16],
            ranks: b[17..28].try_into().unwrap(),
            quested_staff: b[32] != 0,
            learned: u32::from_le_bytes(b[28..32].try_into().unwrap()),
        };
        book.validate()?;
        if book.encode() != b {
            return Err("Noncanonical SNW1 padding".into());
        }
        Ok(book)
    }
}
fn earned(c: Career) -> Result<(), String> {
    if c.main() == Some(Job::Summoner) && crate::melee_skills::career_level(c) >= 75 {
        Ok(())
    } else {
        Err("Summoner merits and quested Staff require earned main SMN 75".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn career(level: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(Job::Summoner, crate::campaign::Campaign::SanDoria)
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
    #[test]
    fn summoner_rewards_are_independently_paid_and_respec_preserves_learned_sources() {
        validate_definition().unwrap();
        let c = career(75);
        let mut b = Book::default();
        let mut pool = crate::merits::Book::default();
        pool.earn(200000);
        let before = (b, pool);
        assert!(b
            .spend(career(74), &mut pool, Merit::PhysicalAccuracy)
            .is_err());
        assert_eq!((b, pool), before);
        for row in [
            Merit::PhysicalAccuracy,
            Merit::MagicAccuracy,
            Merit::MeteorStrike,
            Merit::HeavenlyStrike,
        ] {
            for _ in 0..5 {
                b.spend(c, &mut pool, row).unwrap();
            }
        }
        assert_eq!(
            (b.spent_group(1), b.spent_group(2), pool.points()),
            (10, 10, 0)
        );
        let before = (b, pool);
        assert!(b.spend(c, &mut pool, Merit::GrandFall).is_err());
        assert_eq!((b, pool), before);
        assert!(b.claim(Piece::Weapon));
        assert!(b.learn(crate::summoner::Summon::Carbuncle));
        assert!(b.learn_quested_weapon_skill(c, 230).unwrap());
        assert_eq!(b.respec(c, &mut pool).unwrap(), 20);
        assert_eq!(pool.points(), 20);
        assert!(
            b.claimed(Piece::Weapon)
                && b.quested_weapon_skill()
                && b.learned(crate::summoner::Summon::Carbuncle)
        );
        assert_eq!(Book::decode(&b.encode()).unwrap(), b);
    }
    #[test]
    fn summoner_rewards_zero_and_all_nineteen_acquisitions_have_canonical_codec() {
        let mut b = Book::default();
        assert_eq!(b.encode(), [0; 64]);
        assert!(!b.claim(Piece::Head));
        for summon in crate::summoner::Summon::ALL {
            assert!(!b.learned(summon));
            assert!(b.learn(summon));
            assert!(!b.learn(summon));
            assert!(b.learned_spell(summon.spell()));
        }
        assert!(!b.learned_spell(307));
        let bytes = b.encode();
        assert_eq!(&bytes[..4], b"SNW1");
        assert_eq!(Book::decode(&bytes).unwrap(), b);
        for at in [4, 8, 16, 17, 31, 32, 33, 63] {
            let mut bad = bytes;
            bad[at] ^= 128;
            assert!(Book::decode(&bad).is_err(), "accepted byte{at}");
        }
        let mut bad = bytes;
        bad[17..22].copy_from_slice(&[5, 5, 1, 0, 0]);
        assert!(Book::decode(&bad).is_err());
        let mut bad = bytes;
        bad[22..28].copy_from_slice(&[5, 5, 1, 0, 0, 0]);
        assert!(Book::decode(&bad).is_err());
    }
}
