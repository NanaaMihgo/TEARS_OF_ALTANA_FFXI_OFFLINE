//! Independent earned PUP ownership, quest receipts and paid merit allocations.
//! Source routes and numerical prices are bounded authored offline policy.
use crate::{
    artifact_chains::Piece,
    jobs::{Career, Job},
    puppetmaster::Merits,
};

pub const RECORD_SIZE: usize = 128;
pub const MERIT_SOURCE: &str = include_str!("../content/campaign/puppetmaster-merits.txt");
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Merit {
    MeleeSkill = 1,
    RangedSkill,
    MagicSkill,
    Activate,
    Repair,
    RoleReversal,
    Ventriloquy,
    FineTuning,
    Optimization,
}
impl Merit {
    pub const ALL: [Self; 9] = [
        Self::MeleeSkill,
        Self::RangedSkill,
        Self::MagicSkill,
        Self::Activate,
        Self::Repair,
        Self::RoleReversal,
        Self::Ventriloquy,
        Self::FineTuning,
        Self::Optimization,
    ];
    pub const EVERY: [Self; 9] = Self::ALL;
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|m| *m as u8 == id)
            .ok_or("Unknown Puppetmaster merit".into())
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::MeleeSkill => "Automaton Melee Skill",
            Self::RangedSkill => "Automaton Ranged Skill",
            Self::MagicSkill => "Automaton Magic Skill",
            Self::Activate => "Activate Recast",
            Self::Repair => "Repair Recast",
            Self::RoleReversal => "Role Reversal",
            Self::Ventriloquy => "Ventriloquy",
            Self::FineTuning => "Fine-Tuning",
            Self::Optimization => "Optimization",
        }
    }
    pub fn key(self) -> &'static str {
        [
            "melee_skill",
            "ranged_skill",
            "magic_skill",
            "activate",
            "repair",
            "role_reversal",
            "ventriloquy",
            "fine_tuning",
            "optimization",
        ][self as usize - 1]
    }
    pub fn group(self) -> u8 {
        if self as u8 <= 5 {
            1
        } else {
            2
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Component {
    Starter = 1,
    ValoredgeKit,
    SharpshotKit,
    StormwakerKit,
    SoulsootherHead,
    SpiritreaverHead,
}
impl Component {
    pub const ALL: [Self; 6] = [
        Self::Starter,
        Self::ValoredgeKit,
        Self::SharpshotKit,
        Self::StormwakerKit,
        Self::SoulsootherHead,
        Self::SpiritreaverHead,
    ];
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|m| *m as u8 == id)
            .ok_or("Unknown automaton component".into())
    }
    pub fn label(self) -> &'static str {
        [
            "Starter Harlequin and Animator",
            "Valoredge Head and Frame",
            "Sharpshot Head and Frame",
            "Stormwaker Head and Frame",
            "Soulsoother Head",
            "Spiritreaver Head",
        ][self as usize - 1]
    }
    pub fn key(self) -> &'static str {
        [
            "starter",
            "valoredge",
            "sharpshot",
            "stormwaker",
            "soulsoother",
            "spiritreaver",
        ][self as usize - 1]
    }
    pub fn level(self) -> u8 {
        [1, 10, 20, 30, 40, 50][self as usize - 1]
    }
    pub fn price(self) -> u32 {
        [1000, 3000, 6000, 10000, 15000, 20000][self as usize - 1]
    }
}
pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            MERIT_SOURCE.as_bytes(),
            crate::puppetmaster_gear::ARTIFACT_SOURCE.as_bytes(),
            b"PWR1:128:source-receipts-three-quests:ownership54:v1",
        ]
        .concat(),
    )
}
pub fn validate_definition() -> Result<(), String> {
    let lines: Vec<_> = MERIT_SOURCE
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .collect();
    if lines.len() != 13
        || lines[0] != "FFXI_PUPPETMASTER_MERITS 1"
        || lines[1] != "category group1 PUP row-cap5 total-cap10 cost1 level75"
        || lines[2] != "category group2 PUP row-cap5 total-cap10 cost1 level75"
        || lines[12]
            != "policy shared-earned-pool paid-atomic-transactions respec-refunds keep-acquisition-and-clocks"
    {
        return Err("Unknown Puppetmaster merit policy".into());
    }
    for (m, line) in Merit::ALL.into_iter().zip(&lines[3..12]) {
        if *line
            != format!(
                "merit {} {} {}",
                m.group(),
                m.key(),
                m.label().replace(' ', "_")
            )
        {
            return Err("Puppetmaster merit row mismatch".into());
        }
    }
    Ok(())
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    heads: u8,
    frames: u8,
    attachments: u64,
    claimed: u8,
    ranks: [u8; 9],
    quested_fists: bool,
    quests: [u8; 3],
    accepted: [u64; 3],
}
fn quest_index(piece: Piece) -> Option<usize> {
    match piece {
        Piece::Weapon => Some(0),
        Piece::Legs => Some(1),
        Piece::Head => Some(2),
        _ => None,
    }
}
impl Book {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn owned_heads(self) -> u8 {
        self.heads
    }
    pub fn owned_frames(self) -> u8 {
        self.frames
    }
    pub fn owned_attachments(self) -> u64 {
        self.attachments
    }
    pub fn starter_earned(self) -> bool {
        self.heads & 1 != 0 && self.frames & 1 != 0
    }
    pub fn owns(self, c: Component) -> bool {
        self.heads & (1 << (c as u8 - 1)) != 0
    }
    /// Only the authoritative paid source transaction may call this mutator.
    pub fn acquire_component(&mut self, c: Component) -> Result<bool, String> {
        self.validate()?;
        if self.owns(c) {
            return Ok(false);
        }
        if c != Component::Starter && !self.starter_earned() {
            return Err("Earn the starter assembly first".into());
        }
        if c as u8 >= 5 && self.frames != 15 {
            return Err("Earn all three standard frame kits first".into());
        }
        self.heads |= 1 << (c as u8 - 1);
        if c as u8 <= 4 {
            self.frames |= 1 << (c as u8 - 1)
        }
        self.validate()?;
        Ok(true)
    }
    pub fn learned_attachment(self, id: u16) -> bool {
        crate::puppetmaster_gear::attachment_index(id)
            .is_some_and(|i| self.attachments & (1u64 << i) != 0)
    }
    /// The host consumes exactly one actual bag item before publishing this.
    pub fn learn_attachment(&mut self, id: u16) -> Result<bool, String> {
        self.validate()?;
        let i =
            crate::puppetmaster_gear::attachment_index(id).ok_or("Unknown attachment bag item")?;
        if !self.starter_earned() {
            return Err("Earn the starter assembly first".into());
        }
        if self.attachments & (1u64 << i) != 0 {
            return Ok(false);
        }
        self.attachments |= 1u64 << i;
        Ok(true)
    }
    pub fn claimed(self, p: Piece) -> bool {
        self.claimed & (1 << (p as u8 - 1)) != 0
    }
    pub fn quest_stage(self, p: Piece) -> u8 {
        quest_index(p).map_or(0, |i| self.quests[i])
    }
    pub fn three_artifact_quests_complete(self) -> bool {
        self.quests == [3; 3]
    }
    pub fn start_quest(&mut self, p: Piece, tick: u64) -> Result<bool, String> {
        self.validate()?;
        let i = quest_index(p).ok_or("This artifact is a commission")?;
        if !self.starter_earned() || i > 0 && self.quests[i - 1] != 3 {
            return Err("Complete the previous Puppetmaster artifact quest first".into());
        }
        if self.quests[i] != 0 {
            return Ok(false);
        }
        self.quests[i] = 1;
        self.accepted[i] = tick;
        self.validate()?;
        Ok(true)
    }
    /// Trusted host supplies an actual post-acceptance won area encounter.
    pub fn record_victory(&mut self, area: u16, actor: u32, tick: u64) -> Result<bool, String> {
        self.validate()?;
        for (i, p) in [Piece::Weapon, Piece::Legs, Piece::Head]
            .into_iter()
            .enumerate()
        {
            let row = crate::puppetmaster_gear::step(p);
            if self.quests[i] == 1
                && tick > self.accepted[i]
                && row.area == area
                && row.actor == actor
            {
                self.quests[i] = 2;
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Marks `p` earned by its original quest (`crate::quest_log`, an
    /// `artifact` row): the one other way a piece is earned. A quest piece
    /// (weapon, legs, head) closes its engine quest too, in the engine's
    /// order; `false` when it is already earned or out of order.
    pub fn earn_by_quest(&mut self, p: Piece) -> bool {
        if self.claimed(p) || !self.starter_earned() {
            return false;
        }
        let mut next = *self;
        if let Some(i) = quest_index(p) {
            if i > 0 && next.quests[i - 1] != 3 {
                return false;
            }
            next.quests[i] = 3;
        }
        next.claimed |= 1 << (p as u8 - 1);
        if next.validate().is_err() {
            return false;
        }
        *self = next;
        true
    }
    pub fn claim(&mut self, p: Piece) -> Result<bool, String> {
        self.validate()?;
        if self.claimed(p) {
            return Ok(false);
        }
        if let Some(i) = quest_index(p) {
            if self.quests[i] != 2 {
                return Err("Record the accepted quest's actual victory first".into());
            }
            self.quests[i] = 3;
        } else if self.quests[2] == 0 {
            return Err("Accept Puppetmaster Blues before commissioning armor".into());
        }
        self.claimed |= 1 << (p as u8 - 1);
        self.validate()?;
        Ok(true)
    }
    pub fn rank(self, m: Merit) -> u8 {
        self.ranks[m as usize - 1]
    }
    /// re794: the retail merit ranks drive this row once retail merits are
    /// active (`authority::retail_merit_actions::project`).
    pub fn set_merit_rank(&mut self, m: Merit, rank: u8) {
        self.ranks[m as usize - 1] = rank.min(5);
    }
    pub fn spent(self) -> u8 {
        self.ranks.into_iter().sum()
    }
    pub fn spent_group(self, g: u8) -> u8 {
        Merit::ALL
            .into_iter()
            .filter(|m| m.group() == g)
            .map(|m| self.rank(m))
            .sum()
    }
    pub fn merits(self) -> Merits {
        Merits {
            melee_skill: self.ranks[0],
            ranged_skill: self.ranks[1],
            magic_skill: self.ranks[2],
            activate: self.ranks[3],
            repair: self.ranks[4],
            role_reversal: self.ranks[5],
            ventriloquy: self.ranks[6],
            fine_tuning: self.ranks[7],
            optimization: self.ranks[8],
        }
    }
    pub fn spend(
        &mut self,
        c: Career,
        pool: &mut crate::merits::Book,
        m: Merit,
    ) -> Result<bool, String> {
        self.validate()?;
        earned(c)?;
        if !self.starter_earned() || self.rank(m) >= 5 || self.spent_group(m.group()) >= 10 {
            return Err("Puppetmaster merit category is unavailable or full".into());
        }
        let mut next = *self;
        let mut paid = *pool;
        paid.spend_point()?;
        next.ranks[m as usize - 1] += 1;
        next.validate()?;
        *self = next;
        *pool = paid;
        Ok(true)
    }
    pub fn respec(&mut self, c: Career, pool: &mut crate::merits::Book) -> Result<u16, String> {
        self.validate()?;
        earned(c)?;
        let n = u16::from(self.spent());
        let mut paid = *pool;
        paid.refund_points(u32::from(n))?;
        self.ranks = [0; 9];
        *pool = paid;
        Ok(n)
    }
    pub fn quested_weapon_skill(self) -> bool {
        self.quested_fists
    }
    pub fn learn_quested_weapon_skill(&mut self, c: Career, skill: u16) -> Result<bool, String> {
        self.validate()?;
        earned(c)?;
        if !self.starter_earned() || skill < 250 {
            return Err("Earn Hand-to-Hand 250 before this study".into());
        }
        if self.quested_fists {
            return Ok(false);
        }
        self.quested_fists = true;
        Ok(true)
    }
    pub fn validate(self) -> Result<(), String> {
        if self.heads & !63 != 0
            || self.frames & !15 != 0
            || self.heads & 15 != self.frames
            || self.heads & 48 != 0 && self.frames != 15
            || self.attachments >> 54 != 0
            || self.claimed & !63 != 0
            || self.ranks.into_iter().any(|n| n > 5)
            || self.spent_group(1) > 10
            || self.spent_group(2) > 10
            || self.quests.into_iter().any(|n| n > 3)
            || self.quests[1] > 0 && self.quests[0] != 3
            || self.quests[2] > 0 && self.quests[1] != 3
            || (!self.starter_earned() && self.used())
            || self
                .quests
                .iter()
                .zip(self.accepted)
                .any(|(s, t)| *s == 0 && t != 0)
        {
            return Err("Invalid Puppetmaster ownership or progression".into());
        }
        for p in [Piece::Weapon, Piece::Legs, Piece::Head] {
            if self.claimed(p) != (self.quest_stage(p) == 3) {
                return Err("Puppetmaster artifact claim lacks its quest receipt".into());
            }
        }
        if [Piece::Body, Piece::Hands, Piece::Feet]
            .into_iter()
            .any(|p| self.claimed(p))
            && self.quests[2] == 0
        {
            return Err("Puppetmaster commission lacks its quest prerequisite".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"PWR1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16] = self.heads;
        b[17] = self.frames;
        b[18] = self.claimed;
        b[19] = u8::from(self.quested_fists);
        b[20..29].copy_from_slice(&self.ranks);
        b[32..35].copy_from_slice(&self.quests);
        for (i, t) in self.accepted.into_iter().enumerate() {
            b[40 + 8 * i..48 + 8 * i].copy_from_slice(&t.to_le_bytes())
        }
        b[64..72].copy_from_slice(&self.attachments.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown PWR1 extent".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"PWR1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[19] > 1
        {
            return Err("Unknown PWR1 policy".into());
        }
        let book = Self {
            heads: b[16],
            frames: b[17],
            claimed: b[18],
            quested_fists: b[19] != 0,
            ranks: b[20..29].try_into().unwrap(),
            quests: b[32..35].try_into().unwrap(),
            accepted: std::array::from_fn(|i| {
                u64::from_le_bytes(b[40 + i * 8..48 + i * 8].try_into().unwrap())
            }),
            attachments: u64::from_le_bytes(b[64..72].try_into().unwrap()),
        };
        book.validate()?;
        if book.encode() != b {
            return Err("Noncanonical PWR1 padding".into());
        }
        Ok(book)
    }
}
fn earned(c: Career) -> Result<(), String> {
    if c.main() == Some(Job::Puppetmaster) && crate::melee_skills::career_level(c) >= 75 {
        Ok(())
    } else {
        Err("Earned main Puppetmaster75 is required".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_rewards_require_paid_ownership_and_distinct_post_acceptance_proofs() {
        validate_definition().unwrap();
        let mut b = Book::default();
        assert_eq!(b.encode(), [0; 128]);
        assert!(b.start_quest(Piece::Weapon, 1).is_err());
        assert!(b.acquire_component(Component::Starter).unwrap());
        assert!(!b.acquire_component(Component::Starter).unwrap());
        assert!(b.acquire_component(Component::SoulsootherHead).is_err());
        assert!(b.start_quest(Piece::Weapon, 100).unwrap());
        assert!(!b.record_victory(162, 0x010a2007, 100).unwrap());
        assert!(!b.record_victory(162, 0x010a20bf, 101).unwrap());
        assert!(b.claim(Piece::Weapon).is_err());
        assert!(b.record_victory(162, 0x010a2007, 101).unwrap());
        assert!(b.claim(Piece::Weapon).unwrap());
        assert!(!b.claim(Piece::Weapon).unwrap());
        assert!(b.start_quest(Piece::Head, 102).is_err());
        assert!(!b.three_artifact_quests_complete());
        for (p, a, id) in [
            (Piece::Legs, 195, 0x010c3059),
            (Piece::Head, 162, 0x010a20bf),
        ] {
            assert!(b.start_quest(p, 102).unwrap());
            assert!(b.record_victory(a, id, 103).unwrap());
            assert!(b.claim(p).unwrap());
        }
        assert!(b.three_artifact_quests_complete());
        assert!(b.claim(Piece::Body).unwrap());
        assert_eq!(Book::decode(&b.encode()).unwrap(), b);
    }
    #[test]
    fn puppetmaster_rewards_codec_rejects_unearned_and_reserved_bits() {
        let mut b = Book::default();
        b.acquire_component(Component::Starter).unwrap();
        for id in crate::puppetmaster_gear::ATTACHMENT_IDS {
            assert!(b.learn_attachment(id).unwrap());
            assert!(!b.learn_attachment(id).unwrap());
        }
        let bytes = b.encode();
        assert_eq!(Book::decode(&bytes).unwrap(), b);
        for at in [4, 8, 16, 17, 19, 29, 35, 39, 71, 72, 127] {
            let mut bad = bytes;
            bad[at] ^= 128;
            assert!(Book::decode(&bad).is_err(), "accepted{at}");
        }
    }
}
