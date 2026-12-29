//! Earned merits: the post-cap point sink, Group-1 categories, and source-defined group-2 rows.
//!
//! Every number here is authored offline policy read from `merits.txt`; the
//! dictionary pages these rows come from record no point rate, no cap and no
//! potency. Points are earned only by ordinary level-75 play
//! ([`crate::jobs::Career::award_with_merit`]), one point per 10,000 EXP the cap
//! would otherwise discard, and only when the cap in force is the earned level 75
//! and the main job has actually reached it: a career at the level-50 cap banks
//! nothing. One allocation costs one point, a row belongs to one job, and only the
//! active main job's allocations take effect. Respec refunds the current job's
//! allocations. The pool is persisted in the appended MRT1 extent as save revision 103 /
//! journal revision 89 and presented on the merit panel.
use crate::jobs::{Career, Job};

pub const SOURCE: &str = include_str!("../content/campaign/merits.txt");
/// Independent merit extent; no frozen JAB/JAH/JAM/TRT/THF/MHH/FAL extent widens.
pub const RECORD_SIZE: usize = 66;
/// Authored post-cap EXP per earned point.
pub const POINTS_PER_EXCESS: u32 = 10_000;
/// Authored cap for the shared earned pool.
pub const POOL_CAP: u32 = 30;
pub const ROW_COST: u8 = 1;
/// Group-2 rows unlock at the earned main-job cap.
pub const LEVEL: u8 = 75;
pub const ABILITIES: usize = 8;

/// First general merit category: attributes. The category's existence is
/// source-backed by the official 2005 merit category list; the eight-rank cap
/// and +1 STR per allocation are authored offline policy.
pub const GENERAL_ATTRIBUTE_CAP: u8 = 8;
pub const GENERAL_ATTRIBUTE_PER_POINT: u16 = 1;
/// Authored offline policy for the new Vitality category.
pub const GENERAL_VITALITY_CAP: u8 = 8;
pub const GENERAL_VITALITY_PER_POINT: u16 = 1;
pub const GENERAL_RECORD_SIZE: usize = 16;
pub const GENERAL_VITALITY_RECORD_SIZE: usize = 16;
/// Authored offline policy for the Dexterity category.
pub const GENERAL_DEXTERITY_CAP: u8 = 8;
pub const GENERAL_DEXTERITY_PER_POINT: u16 = 1;
pub const GENERAL_DEXTERITY_RECORD_SIZE: usize = 16;
/// Authored offline policy for the remaining four attributes.
pub const GENERAL_ATTRIBUTE_EXTENSION_CAP: u8 = 8;
pub const GENERAL_ATTRIBUTE_EXTENSION_PER_POINT: u16 = 1;
pub const GENERAL_ATTRIBUTE_EXTENSION_RECORD_SIZE: usize = 16;

/// One Group-1 Combat Skills merit row. Retail sources confirm the category
/// and group structure; this offline slice chooses its cap and per-rank value.
pub const GROUP1_EVASION_CAP: u8 = 4;
pub const GROUP1_EVASION_PER_RANK: u16 = 1;
/// HP/MP category existence is source-backed; per-rank values are offline policy.
pub const GROUP1_HP_CAP: u8 = 8;
pub const GROUP1_HP_PER_RANK: u16 = 10;
pub const GROUP1_MP_CAP: u8 = 8;
pub const GROUP1_MP_PER_RANK: u16 = 10;
/// Authored offline policy for the Enhancing Magic Group-1 skill category.
pub const GROUP1_ENHANCING_CAP: u8 = 8;
pub const GROUP1_ENHANCING_SKILL_PER_RANK: u16 = 3;
/// Authored offline bonus to player enfeebling spell resist chance.
pub const GROUP1_ENFEEBLING_CAP: u8 = 8;
pub const GROUP1_ENFEEBLING_RESIST_PERCENT_PER_RANK: u8 = 2;
/// Authored offline elemental Magic Attack Bonus per rank.
pub const GROUP1_ELEMENTAL_CAP: u8 = 8;
pub const GROUP1_ELEMENTAL_MAGIC_ATK_PERCENT_PER_RANK: u8 = 2;
/// Authored offline bonus to direct player healing spell potency.
pub const GROUP1_HEALING_CAP: u8 = 8;
pub const GROUP1_HEALING_PERCENT_PER_RANK: u8 = 2;
/// Authored offline bonus to player Banish/Holy damage.
pub const GROUP1_DIVINE_CAP: u8 = 8;
pub const GROUP1_DIVINE_MAGIC_ATK_PERCENT_PER_RANK: u8 = 2;
pub const GROUP1_RECORD_SIZE: usize = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Group1Book {
    evasion: u8,
    hp: u8,
    mp: u8,
    enhancing: u8,
    enfeebling: u8,
    elemental: u8,
    healing: u8,
    divine: u8,
}

impl Group1Book {
    pub fn evasion(self) -> u8 {
        self.evasion
    }
    pub fn spent(self) -> u32 {
        u32::from(self.evasion)
            + u32::from(self.hp)
            + u32::from(self.mp)
            + u32::from(self.enhancing)
            + u32::from(self.enfeebling)
            + u32::from(self.elemental)
            + u32::from(self.healing)
            + u32::from(self.divine)
    }
    pub fn used(self) -> bool {
        self.evasion != 0
            || self.hp != 0
            || self.mp != 0
            || self.enhancing != 0
            || self.enfeebling != 0
            || self.elemental != 0
            || self.healing != 0
            || self.divine != 0
    }
    pub fn evasion_bonus(self) -> u16 {
        u16::from(self.evasion) * GROUP1_EVASION_PER_RANK
    }
    pub fn hp(self) -> u8 {
        self.hp
    }
    pub fn hp_bonus(self) -> u16 {
        u16::from(self.hp) * GROUP1_HP_PER_RANK
    }
    pub fn mp(self) -> u8 {
        self.mp
    }
    pub fn mp_bonus(self) -> u16 {
        u16::from(self.mp) * GROUP1_MP_PER_RANK
    }
    pub fn enhancing(self) -> u8 {
        self.enhancing
    }
    pub fn enhancing_skill_bonus(self) -> u16 {
        u16::from(self.enhancing) * GROUP1_ENHANCING_SKILL_PER_RANK
    }
    pub fn enfeebling(self) -> u8 {
        self.enfeebling
    }
    pub fn enfeebling_resist_bonus(self) -> u8 {
        self.enfeebling * GROUP1_ENFEEBLING_RESIST_PERCENT_PER_RANK
    }
    pub fn elemental(self) -> u8 {
        self.elemental
    }
    pub fn elemental_magic_atk_bonus(self) -> u8 {
        self.elemental * GROUP1_ELEMENTAL_MAGIC_ATK_PERCENT_PER_RANK
    }
    pub fn healing(self) -> u8 {
        self.healing
    }
    pub fn healing_potency_bonus(self) -> u8 {
        self.healing * GROUP1_HEALING_PERCENT_PER_RANK
    }
    pub fn divine(self) -> u8 {
        self.divine
    }
    pub fn divine_magic_atk_bonus(self) -> u8 {
        self.divine * GROUP1_DIVINE_MAGIC_ATK_PERCENT_PER_RANK
    }
    pub fn spend_evasion(&mut self, pool: &mut Book) -> Result<bool, String> {
        if self.evasion >= GROUP1_EVASION_CAP {
            return Err("Group-1 Evasion merit category is full".into());
        }
        if pool.points() < u32::from(ROW_COST) {
            return Err("Not enough merit points".into());
        }
        let mut next_pool = *pool;
        let mut next = *self;
        next_pool.spend_point()?;
        next.evasion += 1;
        *pool = next_pool;
        *self = next;
        Ok(true)
    }
    pub fn spend_hp(&mut self, pool: &mut Book) -> Result<bool, String> {
        if self.hp >= GROUP1_HP_CAP {
            return Err("Group-1 HP merit category is full".into());
        }
        if pool.points() < u32::from(ROW_COST) {
            return Err("Not enough merit points".into());
        }
        let mut next_pool = *pool;
        let mut next = *self;
        next_pool.spend_point()?;
        next.hp += 1;
        *pool = next_pool;
        *self = next;
        Ok(true)
    }
    pub fn spend_mp(&mut self, pool: &mut Book) -> Result<bool, String> {
        if self.mp >= GROUP1_MP_CAP {
            return Err("Group-1 MP merit category is full".into());
        }
        if pool.points() < u32::from(ROW_COST) {
            return Err("Not enough merit points".into());
        }
        let mut next_pool = *pool;
        let mut next = *self;
        next_pool.spend_point()?;
        next.mp += 1;
        *pool = next_pool;
        *self = next;
        Ok(true)
    }
    pub fn spend_enhancing(&mut self, pool: &mut Book) -> Result<bool, String> {
        if self.enhancing >= GROUP1_ENHANCING_CAP {
            return Err("Group-1 Enhancing Magic merit category is full".into());
        }
        if pool.points() < u32::from(ROW_COST) {
            return Err("Not enough merit points".into());
        }
        let mut next_pool = *pool;
        let mut next = *self;
        next_pool.spend_point()?;
        next.enhancing += 1;
        *pool = next_pool;
        *self = next;
        Ok(true)
    }
    pub fn spend_enfeebling(&mut self, pool: &mut Book) -> Result<bool, String> {
        if self.enfeebling >= GROUP1_ENFEEBLING_CAP {
            return Err("Group-1 Enfeebling Magic merit category is full".into());
        }
        if pool.points() < u32::from(ROW_COST) {
            return Err("Not enough merit points".into());
        }
        let mut next_pool = *pool;
        let mut next = *self;
        next_pool.spend_point()?;
        next.enfeebling += 1;
        *pool = next_pool;
        *self = next;
        Ok(true)
    }
    pub fn spend_elemental(&mut self, pool: &mut Book) -> Result<bool, String> {
        if self.elemental >= GROUP1_ELEMENTAL_CAP {
            return Err("Group-1 Elemental Magic merit category is full".into());
        }
        if pool.points() < u32::from(ROW_COST) {
            return Err("Not enough merit points".into());
        }
        let mut next_pool = *pool;
        let mut next = *self;
        next_pool.spend_point()?;
        next.elemental += 1;
        *pool = next_pool;
        *self = next;
        Ok(true)
    }
    pub fn spend_healing(&mut self, pool: &mut Book) -> Result<bool, String> {
        if self.healing >= GROUP1_HEALING_CAP {
            return Err("Group-1 Healing Magic merit category is full".into());
        }
        if pool.points() < u32::from(ROW_COST) {
            return Err("Not enough merit points".into());
        }
        let mut next_pool = *pool;
        let mut next = *self;
        next_pool.spend_point()?;
        next.healing += 1;
        *pool = next_pool;
        *self = next;
        Ok(true)
    }
    pub fn spend_divine(&mut self, pool: &mut Book) -> Result<bool, String> {
        if self.divine >= GROUP1_DIVINE_CAP {
            return Err("Group-1 Divine Magic merit category is full".into());
        }
        if pool.points() < u32::from(ROW_COST) {
            return Err("Not enough merit points".into());
        }
        let mut next_pool = *pool;
        let mut next = *self;
        next_pool.spend_point()?;
        next.divine += 1;
        *pool = next_pool;
        *self = next;
        Ok(true)
    }
    pub fn respec(&mut self, pool: &mut Book) -> Result<u32, String> {
        let mut next_pool = *pool;
        let mut next = *self;
        let refunded = next.spent();
        next_pool.points = (next_pool.points + refunded).min(POOL_CAP);
        next.evasion = 0;
        next.hp = 0;
        next.mp = 0;
        next.enhancing = 0;
        next.enfeebling = 0;
        next.elemental = 0;
        next.healing = 0;
        next.divine = 0;
        *pool = next_pool;
        *self = next;
        Ok(refunded)
    }
    pub fn encode(self) -> [u8; GROUP1_RECORD_SIZE] {
        let mut out = [0; GROUP1_RECORD_SIZE];
        if self.used() {
            out[..4].copy_from_slice(b"G1M8");
            out[4..8].copy_from_slice(&8u32.to_le_bytes());
            let packed = u32::from(self.evasion)
                | (u32::from(self.hp) << 4)
                | (u32::from(self.mp) << 8)
                | (u32::from(self.enhancing) << 12)
                | (u32::from(self.enfeebling) << 16)
                | (u32::from(self.elemental) << 20)
                | (u32::from(self.healing) << 24)
                | (u32::from(self.divine) << 28);
            out[8..12].copy_from_slice(&packed.to_le_bytes());
            out[12..16].copy_from_slice(&group1_v8_identity().to_le_bytes()[..4]);
        }
        out
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != GROUP1_RECORD_SIZE {
            return Err("Unknown Group-1 merit extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        if &bytes[..4] == b"G1M1"
            && bytes[4..8] == 1u32.to_le_bytes()
            && bytes[9] == 0
            && bytes[10..14] == group1_legacy_identity().to_le_bytes()[..4]
            && bytes[14..].iter().all(|b| *b == 0)
            && bytes[8] <= GROUP1_EVASION_CAP
        {
            return Ok(Self {
                evasion: bytes[8],
                hp: 0,
                mp: 0,
                enhancing: 0,
                enfeebling: 0,
                elemental: 0,
                healing: 0,
                divine: 0,
            });
        }
        if &bytes[..4] == b"G1M2"
            && bytes[4..8] == 2u32.to_le_bytes()
            && bytes[10..14] == group1_v2_identity().to_le_bytes()[..4]
            && bytes[14..].iter().all(|b| *b == 0)
            && bytes[8] <= GROUP1_EVASION_CAP
            && bytes[9] <= GROUP1_HP_CAP
        {
            return Ok(Self {
                evasion: bytes[8],
                hp: bytes[9],
                mp: 0,
                enhancing: 0,
                enfeebling: 0,
                elemental: 0,
                healing: 0,
                divine: 0,
            });
        }
        if &bytes[..4] == b"G1M3"
            && bytes[4..8] == 3u32.to_le_bytes()
            && bytes[11..16] == group1_v3_identity().to_le_bytes()[..5]
            && bytes[8] <= GROUP1_EVASION_CAP
            && bytes[9] <= GROUP1_HP_CAP
            && bytes[10] <= GROUP1_MP_CAP
        {
            return Ok(Self {
                evasion: bytes[8],
                hp: bytes[9],
                mp: bytes[10],
                enhancing: 0,
                enfeebling: 0,
                elemental: 0,
                healing: 0,
                divine: 0,
            });
        }
        if &bytes[..4] == b"G1M4"
            && bytes[4..8] == 4u32.to_le_bytes()
            && bytes[12..16] == group1_v4_identity().to_le_bytes()[..4]
            && bytes[8] <= GROUP1_EVASION_CAP
            && bytes[9] <= GROUP1_HP_CAP
            && bytes[10] <= GROUP1_MP_CAP
            && bytes[11] <= GROUP1_ENHANCING_CAP
        {
            return Ok(Self {
                evasion: bytes[8],
                hp: bytes[9],
                mp: bytes[10],
                enhancing: bytes[11],
                enfeebling: 0,
                elemental: 0,
                healing: 0,
                divine: 0,
            });
        }
        if &bytes[..4] == b"G1M5"
            && bytes[4..8] == 5u32.to_le_bytes()
            && bytes[12..16] == group1_v5_identity().to_le_bytes()[..4]
        {
            let packed = u32::from_le_bytes(bytes[8..12].try_into().expect("four-byte merit data"));
            let evasion = (packed & 0x0f) as u8;
            let hp = ((packed >> 4) & 0x0f) as u8;
            let mp = ((packed >> 8) & 0x0f) as u8;
            let enhancing = ((packed >> 12) & 0x0f) as u8;
            let enfeebling = ((packed >> 16) & 0x0f) as u8;
            if evasion > GROUP1_EVASION_CAP
                || hp > GROUP1_HP_CAP
                || mp > GROUP1_MP_CAP
                || enhancing > GROUP1_ENHANCING_CAP
                || enfeebling > GROUP1_ENFEEBLING_CAP
                || (packed >> 20) != 0
            {
                return Err(
                    "Unknown Group-1 merit policy or invalid allocation; preserve save".into(),
                );
            }
            return Ok(Self {
                evasion,
                hp,
                mp,
                enhancing,
                enfeebling,
                elemental: 0,
                healing: 0,
                divine: 0,
            });
        }
        if &bytes[..4] == b"G1M6"
            && bytes[4..8] == 6u32.to_le_bytes()
            && bytes[12..16] == group1_v6_identity().to_le_bytes()[..4]
        {
            let packed = u32::from_le_bytes(bytes[8..12].try_into().expect("four-byte merit data"));
            let evasion = (packed & 0x0f) as u8;
            let hp = ((packed >> 4) & 0x0f) as u8;
            let mp = ((packed >> 8) & 0x0f) as u8;
            let enhancing = ((packed >> 12) & 0x0f) as u8;
            let enfeebling = ((packed >> 16) & 0x0f) as u8;
            let elemental = ((packed >> 20) & 0x0f) as u8;
            if evasion > GROUP1_EVASION_CAP
                || hp > GROUP1_HP_CAP
                || mp > GROUP1_MP_CAP
                || enhancing > GROUP1_ENHANCING_CAP
                || enfeebling > GROUP1_ENFEEBLING_CAP
                || elemental > GROUP1_ELEMENTAL_CAP
                || (packed >> 24) != 0
            {
                return Err(
                    "Unknown Group-1 merit policy or invalid allocation; preserve save".into(),
                );
            }
            return Ok(Self {
                evasion,
                hp,
                mp,
                enhancing,
                enfeebling,
                elemental,
                healing: 0,
                divine: 0,
            });
        }
        if &bytes[..4] == b"G1M7"
            && bytes[4..8] == 7u32.to_le_bytes()
            && bytes[12..16] == group1_v7_identity().to_le_bytes()[..4]
        {
            let packed = u32::from_le_bytes(bytes[8..12].try_into().expect("four-byte merit data"));
            let evasion = (packed & 0x0f) as u8;
            let hp = ((packed >> 4) & 0x0f) as u8;
            let mp = ((packed >> 8) & 0x0f) as u8;
            let enhancing = ((packed >> 12) & 0x0f) as u8;
            let enfeebling = ((packed >> 16) & 0x0f) as u8;
            let elemental = ((packed >> 20) & 0x0f) as u8;
            let healing = ((packed >> 24) & 0x0f) as u8;
            if evasion > GROUP1_EVASION_CAP
                || hp > GROUP1_HP_CAP
                || mp > GROUP1_MP_CAP
                || enhancing > GROUP1_ENHANCING_CAP
                || enfeebling > GROUP1_ENFEEBLING_CAP
                || elemental > GROUP1_ELEMENTAL_CAP
                || healing > GROUP1_HEALING_CAP
                || (packed >> 28) != 0
            {
                return Err(
                    "Unknown Group-1 merit policy or invalid allocation; preserve save".into(),
                );
            }
            return Ok(Self {
                evasion,
                hp,
                mp,
                enhancing,
                enfeebling,
                elemental,
                healing,
                divine: 0,
            });
        }
        if &bytes[..4] != b"G1M8"
            || bytes[4..8] != 8u32.to_le_bytes()
            || bytes[12..16] != group1_v8_identity().to_le_bytes()[..4]
        {
            return Err("Unknown Group-1 merit policy or invalid allocation; preserve save".into());
        }
        let packed = u32::from_le_bytes(bytes[8..12].try_into().expect("four-byte merit data"));
        let evasion = (packed & 0x0f) as u8;
        let hp = ((packed >> 4) & 0x0f) as u8;
        let mp = ((packed >> 8) & 0x0f) as u8;
        let enhancing = ((packed >> 12) & 0x0f) as u8;
        let enfeebling = ((packed >> 16) & 0x0f) as u8;
        let elemental = ((packed >> 20) & 0x0f) as u8;
        let healing = ((packed >> 24) & 0x0f) as u8;
        let divine = ((packed >> 28) & 0x0f) as u8;
        if evasion > GROUP1_EVASION_CAP
            || hp > GROUP1_HP_CAP
            || mp > GROUP1_MP_CAP
            || enhancing > GROUP1_ENHANCING_CAP
            || enfeebling > GROUP1_ENFEEBLING_CAP
            || elemental > GROUP1_ELEMENTAL_CAP
            || healing > GROUP1_HEALING_CAP
            || divine > GROUP1_DIVINE_CAP
        {
            return Err("Unknown Group-1 merit policy or invalid allocation; preserve save".into());
        }
        Ok(Self {
            evasion,
            hp,
            mp,
            enhancing,
            enfeebling,
            elemental,
            healing,
            divine,
        })
    }
}

fn group1_v2_identity() -> u64 {
    crate::area::fingerprint(
        b"group1-merits-v2:evasion-authored-cap4-plus1-skill;hp-authored-cap8-plus10",
    )
}

fn group1_v3_identity() -> u64 {
    crate::area::fingerprint(
        b"group1-merits-v3:evasion-cap4-plus1-skill;hp-cap8-plus10;mp-cap8-plus10",
    )
}

fn group1_v4_identity() -> u64 {
    crate::area::fingerprint(
        b"group1-merits-v4:evasion-cap4-plus1-skill;hp-cap8-plus10;mp-cap8-plus10;enhancing-cap8-plus3-skill",
    )
}

fn group1_v5_identity() -> u64 {
    crate::area::fingerprint(
        b"group1-merits-v5:evasion-cap4-plus1-skill;hp-cap8-plus10;mp-cap8-plus10;enhancing-cap8-plus3-skill;enfeebling-cap8-plus2-resist-percent",
    )
}

fn group1_v6_identity() -> u64 {
    crate::area::fingerprint(
        b"group1-merits-v6:evasion-cap4-plus1-skill;hp-cap8-plus10;mp-cap8-plus10;enhancing-cap8-plus3-skill;enfeebling-cap8-plus2-resist-percent;elemental-cap8-plus2-mab-percent",
    )
}

fn group1_v7_identity() -> u64 {
    crate::area::fingerprint(
        b"group1-merits-v7:evasion-cap4-plus1-skill;hp-cap8-plus10;mp-cap8-plus10;enhancing-cap8-plus3-skill;enfeebling-cap8-plus2-resist-percent;elemental-cap8-plus2-mab-percent;healing-cap8-plus2-potency-percent",
    )
}

fn group1_v8_identity() -> u64 {
    crate::area::fingerprint(
        b"group1-merits-v8:evasion-cap4-plus1-skill;hp-cap8-plus10;mp-cap8-plus10;enhancing-cap8-plus3-skill;enfeebling-cap8-plus2-resist-percent;elemental-cap8-plus2-mab-percent;healing-cap8-plus2-potency-percent;divine-cap8-plus2-mab-percent",
    )
}

fn group1_legacy_identity() -> u64 {
    crate::area::fingerprint(b"group1-combat-skills-v1:evasion:authored-cap4-plus1-skill-per-rank")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GeneralBook {
    strength: u8,
    vitality: u8,
    dexterity: u8,
    agility: u8,
    intelligence: u8,
    mind: u8,
    charisma: u8,
}

impl GeneralBook {
    pub fn strength(self) -> u8 {
        self.strength
    }
    pub fn vitality(self) -> u8 {
        self.vitality
    }
    pub fn dexterity(self) -> u8 {
        self.dexterity
    }
    pub fn agility(self) -> u8 {
        self.agility
    }
    pub fn intelligence(self) -> u8 {
        self.intelligence
    }
    pub fn mind(self) -> u8 {
        self.mind
    }
    pub fn charisma(self) -> u8 {
        self.charisma
    }
    pub fn spent(self) -> u32 {
        u32::from(self.strength)
            + u32::from(self.vitality)
            + u32::from(self.dexterity)
            + u32::from(self.agility)
            + u32::from(self.intelligence)
            + u32::from(self.mind)
            + u32::from(self.charisma)
    }
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn strength_bonus(self) -> u16 {
        u16::from(self.strength) * GENERAL_ATTRIBUTE_PER_POINT
    }
    pub fn vitality_bonus(self) -> u16 {
        u16::from(self.vitality) * GENERAL_VITALITY_PER_POINT
    }
    pub fn dexterity_bonus(self) -> u16 {
        u16::from(self.dexterity) * GENERAL_DEXTERITY_PER_POINT
    }
    pub fn agility_bonus(self) -> u16 {
        u16::from(self.agility) * GENERAL_ATTRIBUTE_EXTENSION_PER_POINT
    }
    pub fn intelligence_bonus(self) -> u16 {
        u16::from(self.intelligence) * GENERAL_ATTRIBUTE_EXTENSION_PER_POINT
    }
    pub fn mind_bonus(self) -> u16 {
        u16::from(self.mind) * GENERAL_ATTRIBUTE_EXTENSION_PER_POINT
    }
    pub fn charisma_bonus(self) -> u16 {
        u16::from(self.charisma) * GENERAL_ATTRIBUTE_EXTENSION_PER_POINT
    }
    pub fn spend_strength(&mut self, pool: &mut Book) -> Result<bool, String> {
        if self.strength >= GENERAL_ATTRIBUTE_CAP {
            return Err("General STR merit category is full".into());
        }
        if pool.points() < u32::from(ROW_COST) {
            return Err("Not enough merit points".into());
        }
        // Stage both records so every refusal leaves both untouched.
        let mut next_pool = *pool;
        let mut next = *self;
        next_pool.spend_point()?;
        next.strength += 1;
        *pool = next_pool;
        *self = next;
        Ok(true)
    }
    pub fn spend_vitality(&mut self, pool: &mut Book) -> Result<bool, String> {
        if self.vitality >= GENERAL_VITALITY_CAP {
            return Err("General VIT merit category is full".into());
        }
        if pool.points() < u32::from(ROW_COST) {
            return Err("Not enough merit points".into());
        }
        let mut next_pool = *pool;
        let mut next = *self;
        next_pool.spend_point()?;
        next.vitality += 1;
        *pool = next_pool;
        *self = next;
        Ok(true)
    }
    pub fn spend_dexterity(&mut self, pool: &mut Book) -> Result<bool, String> {
        if self.dexterity >= GENERAL_DEXTERITY_CAP {
            return Err("General DEX merit category is full".into());
        }
        if pool.points() < u32::from(ROW_COST) {
            return Err("Not enough merit points".into());
        }
        let mut next_pool = *pool;
        let mut next = *self;
        next_pool.spend_point()?;
        next.dexterity += 1;
        *pool = next_pool;
        *self = next;
        Ok(true)
    }
    fn spend_extension(
        &mut self,
        pool: &mut Book,
        category: &'static str,
        current: u8,
    ) -> Result<(), String> {
        if current >= GENERAL_ATTRIBUTE_EXTENSION_CAP {
            return Err(format!("General {category} merit category is full"));
        }
        if pool.points() < u32::from(ROW_COST) {
            return Err("Not enough merit points".into());
        }
        pool.spend_point().map(|_| ())
    }
    pub fn spend_agility(&mut self, pool: &mut Book) -> Result<bool, String> {
        self.spend_extension(pool, "AGI", self.agility)?;
        self.agility += 1;
        Ok(true)
    }
    pub fn spend_intelligence(&mut self, pool: &mut Book) -> Result<bool, String> {
        self.spend_extension(pool, "INT", self.intelligence)?;
        self.intelligence += 1;
        Ok(true)
    }
    pub fn spend_mind(&mut self, pool: &mut Book) -> Result<bool, String> {
        self.spend_extension(pool, "MND", self.mind)?;
        self.mind += 1;
        Ok(true)
    }
    pub fn spend_charisma(&mut self, pool: &mut Book) -> Result<bool, String> {
        self.spend_extension(pool, "CHR", self.charisma)?;
        self.charisma += 1;
        Ok(true)
    }
    pub fn respec(&mut self, pool: &mut Book) -> Result<u32, String> {
        let mut next_pool = *pool;
        let mut next = *self;
        let refunded = next.spent();
        next_pool.points = (next_pool.points + refunded).min(POOL_CAP);
        next.strength = 0;
        next.vitality = 0;
        next.dexterity = 0;
        next.agility = 0;
        next.intelligence = 0;
        next.mind = 0;
        next.charisma = 0;
        *pool = next_pool;
        *self = next;
        Ok(refunded)
    }
    pub fn encode(self) -> [u8; GENERAL_RECORD_SIZE] {
        let mut out = [0; GENERAL_RECORD_SIZE];
        if self.strength != 0 {
            out[..4].copy_from_slice(b"GMH1");
            out[4..8].copy_from_slice(&1u32.to_le_bytes());
            out[8] = self.strength;
            out[10..14].copy_from_slice(&general_identity().to_le_bytes()[..4]);
        }
        out
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != GENERAL_RECORD_SIZE {
            return Err("Unknown general merit extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        if &bytes[..4] != b"GMH1"
            || bytes[4..8] != 1u32.to_le_bytes()
            || bytes[9] != 0
            || bytes[10..14] != general_identity().to_le_bytes()[..4]
            || bytes[14..].iter().any(|b| *b != 0)
            || bytes[8] > GENERAL_ATTRIBUTE_CAP
        {
            return Err("Unknown general merit policy or invalid allocation; preserve save".into());
        }
        Ok(Self {
            strength: bytes[8],
            vitality: 0,
            dexterity: 0,
            agility: 0,
            intelligence: 0,
            mind: 0,
            charisma: 0,
        })
    }
    /// The Vitality category is appended separately so the GMH1 Strength
    /// record and all save108/r92 decoders retain their exact extent.
    pub fn encode_vitality(self) -> [u8; GENERAL_VITALITY_RECORD_SIZE] {
        let mut out = [0; GENERAL_VITALITY_RECORD_SIZE];
        if self.vitality != 0 {
            out[..4].copy_from_slice(b"GMV1");
            out[4..8].copy_from_slice(&1u32.to_le_bytes());
            out[8] = self.vitality;
            out[10..14].copy_from_slice(&vitality_identity().to_le_bytes()[..4]);
        }
        out
    }
    pub fn with_vitality_record(mut self, bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != GENERAL_VITALITY_RECORD_SIZE {
            return Err("Unknown general Vitality merit extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(self);
        }
        if &bytes[..4] != b"GMV1"
            || bytes[4..8] != 1u32.to_le_bytes()
            || bytes[9] != 0
            || bytes[10..14] != vitality_identity().to_le_bytes()[..4]
            || bytes[14..].iter().any(|b| *b != 0)
            || bytes[8] > GENERAL_VITALITY_CAP
        {
            return Err(
                "Unknown general Vitality policy or invalid allocation; preserve save".into(),
            );
        }
        self.vitality = bytes[8];
        Ok(self)
    }
    /// Dexterity is appended after the frozen vitality record.
    pub fn encode_dexterity(self) -> [u8; GENERAL_DEXTERITY_RECORD_SIZE] {
        let mut out = [0; GENERAL_DEXTERITY_RECORD_SIZE];
        if self.dexterity != 0 {
            out[..4].copy_from_slice(b"GMD1");
            out[4..8].copy_from_slice(&1u32.to_le_bytes());
            out[8] = self.dexterity;
            out[10..14].copy_from_slice(&dexterity_identity().to_le_bytes()[..4]);
        }
        out
    }
    pub fn with_dexterity_record(mut self, bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != GENERAL_DEXTERITY_RECORD_SIZE {
            return Err("Unknown general Dexterity merit extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(self);
        }
        if &bytes[..4] != b"GMD1"
            || bytes[4..8] != 1u32.to_le_bytes()
            || bytes[9] != 0
            || bytes[10..14] != dexterity_identity().to_le_bytes()[..4]
            || bytes[14..].iter().any(|b| *b != 0)
            || bytes[8] > GENERAL_DEXTERITY_CAP
        {
            return Err(
                "Unknown general Dexterity policy or invalid allocation; preserve save".into(),
            );
        }
        self.dexterity = bytes[8];
        Ok(self)
    }
    /// AGI/INT/MND/CHR share a separate four-byte policy record.
    pub fn encode_attribute_extension(self) -> [u8; GENERAL_ATTRIBUTE_EXTENSION_RECORD_SIZE] {
        let mut out = [0; GENERAL_ATTRIBUTE_EXTENSION_RECORD_SIZE];
        if self.agility + self.intelligence + self.mind + self.charisma != 0 {
            out[..4].copy_from_slice(b"GMA1");
            out[4..8].copy_from_slice(&1u32.to_le_bytes());
            out[8] = self.agility;
            out[9] = self.intelligence;
            out[10] = self.mind;
            out[11] = self.charisma;
            out[12..16].copy_from_slice(&attribute_extension_identity().to_le_bytes()[..4]);
        }
        out
    }
    pub fn with_attribute_extension_record(mut self, bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != GENERAL_ATTRIBUTE_EXTENSION_RECORD_SIZE {
            return Err("Unknown general attribute merit extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(self);
        }
        if &bytes[..4] != b"GMA1"
            || bytes[4..8] != 1u32.to_le_bytes()
            || bytes[12..16] != attribute_extension_identity().to_le_bytes()[..4]
            || bytes[8..12]
                .iter()
                .any(|v| *v > GENERAL_ATTRIBUTE_EXTENSION_CAP)
        {
            return Err(
                "Unknown general attribute merit policy or invalid allocation; preserve save"
                    .into(),
            );
        }
        self.agility = bytes[8];
        self.intelligence = bytes[9];
        self.mind = bytes[10];
        self.charisma = bytes[11];
        Ok(self)
    }
}

fn general_identity() -> u64 {
    crate::area::fingerprint(
        b"general-merits-v1:official-attributes-category:authored-STR-cap8-plus1",
    )
}
fn vitality_identity() -> u64 {
    crate::area::fingerprint(
        b"general-merits-v1:official-attributes-category:authored-VIT-cap8-plus1",
    )
}
fn dexterity_identity() -> u64 {
    crate::area::fingerprint(
        b"general-merits-v1:official-attributes-category:authored-DEX-cap8-plus1",
    )
}
fn attribute_extension_identity() -> u64 {
    crate::area::fingerprint(
        b"general-merits-v1:official-attributes-category:authored-AGI-INT-MND-CHR-cap8-plus1",
    )
}

/// The closed group-2 set of this milestone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Group2 {
    PhalanxII = 17,
    ProtectraV = 18,
    ShellraV = 19,
    FlareII = 20,
    FreezeII = 21,
    TornadoII = 22,
    QuakeII = 23,
    BurstII = 24,
    FloodII = 25,
    BioIII = 26,
    BlindII = 27,

    WarriorsCharge = 1,
    Tomahawk = 2,
    Savagery = 3,
    AggressiveAim = 4,
    Mantra = 5,
    FormlessStrikes = 6,
    Invigorate = 7,
    Penance = 8,
    Martyr = 9,
    Devotion = 10,
    AssassinsCharge = 11,
    Feint = 12,
    AuraSteal = 13,
    DiaIII = 14,
    SlowII = 15,
    ParalyzeII = 16,
}

/// What a row's magnitude states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Percent,
    Accuracy,
    Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effect {
    pub kind: Kind,
    pub value: u16,
}

impl Group2 {
    pub const EVERY: [Self; 27] = [
        Self::WarriorsCharge,
        Self::Tomahawk,
        Self::Savagery,
        Self::AggressiveAim,
        Self::Mantra,
        Self::FormlessStrikes,
        Self::Invigorate,
        Self::Penance,
        Self::Martyr,
        Self::Devotion,
        Self::AssassinsCharge,
        Self::Feint,
        Self::AuraSteal,
        Self::DiaIII,
        Self::SlowII,
        Self::ParalyzeII,
        Self::PhalanxII,
        Self::ProtectraV,
        Self::ShellraV,
        Self::FlareII,
        Self::FreezeII,
        Self::TornadoII,
        Self::QuakeII,
        Self::BurstII,
        Self::FloodII,
        Self::BioIII,
        Self::BlindII,
    ];
    /// Rows with an ordinary command of their own.
    pub const ABILITY: [Self; ABILITIES] = [
        Self::WarriorsCharge,
        Self::Tomahawk,
        Self::Mantra,
        Self::FormlessStrikes,
        Self::Martyr,
        Self::Devotion,
        Self::AssassinsCharge,
        Self::Feint,
    ];
    pub fn spell(self) -> Option<crate::spellbook::Spell> {
        use crate::spellbook::Spell;
        match self {
            Self::PhalanxII => Some(Spell::PhalanxII),
            Self::ProtectraV => Some(Spell::ProtectraV),
            Self::ShellraV => Some(Spell::ShellraV),
            Self::FlareII => Some(Spell::FlareII),
            Self::FreezeII => Some(Spell::FreezeII),
            Self::TornadoII => Some(Spell::TornadoII),
            Self::QuakeII => Some(Spell::QuakeII),
            Self::BurstII => Some(Spell::BurstII),
            Self::FloodII => Some(Spell::FloodII),
            Self::BioIII => Some(Spell::BioIII),
            Self::BlindII => Some(Spell::BlindII),
            Self::DiaIII => Some(Spell::DiaIII),
            Self::SlowII => Some(Spell::SlowII),
            Self::ParalyzeII => Some(Spell::ParalyzeII),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::PhalanxII => "phalanxii",
            Self::ProtectraV => "protectrav",
            Self::ShellraV => "shellrav",
            Self::FlareII => "flareii",
            Self::FreezeII => "freezeii",
            Self::TornadoII => "tornadoii",
            Self::QuakeII => "quakeii",
            Self::BurstII => "burstii",
            Self::FloodII => "floodii",
            Self::BioIII => "bioiii",
            Self::BlindII => "blindii",

            Self::WarriorsCharge => "warriorscharge",
            Self::Tomahawk => "tomahawk",
            Self::Savagery => "savagery",
            Self::AggressiveAim => "aggressiveaim",
            Self::Mantra => "mantra",
            Self::FormlessStrikes => "formlessstrikes",
            Self::Invigorate => "invigorate",
            Self::Penance => "penance",
            Self::Martyr => "martyr",
            Self::Devotion => "devotion",
            Self::AssassinsCharge => "assassinscharge",
            Self::Feint => "feint",
            Self::AuraSteal => "aurasteal",
            Self::DiaIII => "diaiii",
            Self::SlowII => "slowii",
            Self::ParalyzeII => "paralyzeii",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::PhalanxII => "Phalanx II",
            Self::ProtectraV => "Protectra V",
            Self::ShellraV => "Shellra V",
            Self::FlareII => "Flare II",
            Self::FreezeII => "Freeze II",
            Self::TornadoII => "Tornado II",
            Self::QuakeII => "Quake II",
            Self::BurstII => "Burst II",
            Self::FloodII => "Flood II",
            Self::BioIII => "Bio III",
            Self::BlindII => "Blind II",

            Self::WarriorsCharge => "Warrior's Charge",
            Self::Tomahawk => "Tomahawk",
            Self::Savagery => "Savagery",
            Self::AggressiveAim => "Aggressive Aim",
            Self::Mantra => "Mantra",
            Self::FormlessStrikes => "Formless Strikes",
            Self::Invigorate => "Invigorate",
            Self::Penance => "Penance",
            Self::Martyr => "Martyr",
            Self::Devotion => "Devotion",
            Self::AssassinsCharge => "Assassin's Charge",
            Self::Feint => "Feint",
            Self::AuraSteal => "Aura Steal",
            Self::DiaIII => "Dia III",
            Self::SlowII => "Slow II",
            Self::ParalyzeII => "Paralyze II",
        }
    }
    /// Whether the merit is an ability the player uses, not a trait or spell.
    pub fn used(self) -> bool {
        matches!(
            self,
            Self::WarriorsCharge
                | Self::Tomahawk
                | Self::Mantra
                | Self::FormlessStrikes
                | Self::Martyr
                | Self::Devotion
                | Self::AssassinsCharge
                | Self::Feint
        )
    }
    /// Every row belongs to exactly one job; a support job never earns it.
    pub fn job(self) -> Job {
        match self {
            Self::PhalanxII => Job::RedMage,
            Self::ProtectraV => Job::WhiteMage,
            Self::ShellraV => Job::WhiteMage,
            Self::FlareII => Job::BlackMage,
            Self::FreezeII => Job::BlackMage,
            Self::TornadoII => Job::BlackMage,
            Self::QuakeII => Job::BlackMage,
            Self::BurstII => Job::BlackMage,
            Self::FloodII => Job::BlackMage,
            Self::BioIII => Job::RedMage,
            Self::BlindII => Job::RedMage,

            Self::WarriorsCharge | Self::Tomahawk | Self::Savagery | Self::AggressiveAim => {
                Job::Warrior
            }
            Self::Mantra | Self::FormlessStrikes | Self::Invigorate | Self::Penance => Job::Monk,
            Self::Martyr | Self::Devotion => Job::WhiteMage,
            Self::AssassinsCharge | Self::Feint | Self::AuraSteal => Job::Thief,
            Self::DiaIII | Self::SlowII | Self::ParalyzeII => Job::RedMage,
        }
    }
    pub fn is_ability(self) -> bool {
        Self::ABILITY.contains(&self)
    }
    /// re794: the LandSandBoat merit this row is (none for the spell rows:
    /// LandSandBoat teaches those spells at job level 75, not by merit).
    pub fn retail_key(self) -> Option<&'static str> {
        Some(match self {
            Self::WarriorsCharge => "warriors_charge",
            Self::Tomahawk => "tomahawk",
            Self::Savagery => "savagery",
            Self::AggressiveAim => "aggressive_aim",
            Self::Mantra => "mantra",
            Self::FormlessStrikes => "formless_strikes",
            Self::Invigorate => "invigorate",
            Self::Penance => "penance",
            Self::Martyr => "martyr",
            Self::Devotion => "devotion",
            Self::AssassinsCharge => "assassins_charge",
            Self::Feint => "feint",
            Self::AuraSteal => "aura_steal",
            _ => return None,
        })
    }
    fn ability_index(self) -> Option<usize> {
        Self::ABILITY.iter().position(|r| *r == self)
    }
    /// The quantity the row's own consumer changes.
    fn effect_kind(self) -> Kind {
        if self.spell().is_some_and(crate::complete_magic::merit) {
            return Kind::Value;
        }
        match self {
            Self::Tomahawk | Self::Devotion | Self::DiaIII | Self::SlowII | Self::ParalyzeII => {
                Kind::Value
            }
            Self::AggressiveAim | Self::FormlessStrikes => Kind::Accuracy,
            _ => Kind::Percent,
        }
    }
    /// Rows whose effect holds for a window instead of one action.
    fn windowed(self) -> bool {
        matches!(
            self,
            Self::Mantra | Self::FormlessStrikes | Self::Feint | Self::AuraSteal
        )
    }
    fn from_key(key: &str) -> Option<Self> {
        Self::EVERY.into_iter().find(|r| r.key() == key)
    }
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|r| *r as u8 == id)
            .ok_or_else(|| "Unknown merit row".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub row: Group2,
    pub cost: u8,
    pub effect: Effect,
    /// Recast in server seconds for an ability row, zero for a trait.
    pub recast: u16,
    /// Authored window in 60 Hz ticks, zero for rows without one.
    pub duration: u16,
    /// Martyr's authored share of the player's maximum HP.
    pub hp_cost: u8,
    /// Devotion's authored price in the player's own MP.
    pub mp_price: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Category {
    pub job: Job,
    pub cap: u8,
}

fn job_matches(token: &str, job: Job) -> bool {
    token
        == match job {
            Job::Warrior => "WAR",
            Job::Monk => "MNK",
            Job::WhiteMage => "WHM",
            Job::BlackMage => "BLM",
            Job::RedMage => "RDM",
            Job::Thief => "THF",
            Job::Paladin => "PLD",
            Job::DarkKnight => "DRK",
            Job::Beastmaster => "BST",
            Job::Bard => "BRD",
            Job::Ranger => "RNG",
            Job::Samurai => "SAM",
            Job::Ninja => "NIN",
            Job::Dragoon => "DRG",
            Job::Summoner => "SMN",
            Job::BlueMage => "BLU",
            Job::Corsair => "COR",
            Job::Puppetmaster => "PUP",
            Job::Dancer => "DNC",
            Job::Scholar => "SCH",
            Job::Geomancer => "GEO",
            Job::RuneFencer => "RUN",
        }
}

fn parse_kind(token: &str, expected: Kind, value: u16) -> Result<Effect, String> {
    let kind = match token {
        "percent" => Kind::Percent,
        "accuracy" => Kind::Accuracy,
        "value" => Kind::Value,
        _ => return Err("Unknown merit effect".into()),
    };
    if kind != expected {
        return Err("Merit effect does not match its row".into());
    }
    if value == 0 || value > 999 || (kind != Kind::Value && value > 100) {
        return Err("Merit magnitude out of range".into());
    }
    Ok(Effect { kind, value })
}

fn parse_body(text: &str) -> Result<Vec<Row>, String> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_MERITS 1") {
        return Err("Unknown merit header".into());
    }
    let mut rows: Vec<Row> = Vec::new();
    let mut categories: Vec<Category> = Vec::new();
    let mut record = false;
    for line in lines.filter(|l| !l.is_empty()) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields[0] {
            "record" => {
                if fields
                    != [
                        "record",
                        "MRT1",
                        "revision1",
                        "group2-and-group1",
                        "earned-not-granted",
                        "no-retail-numbers",
                    ]
                    || record
                {
                    return Err("Unknown merit record line".into());
                }
                record = true;
            }
            "policy" => {}
            "category" => {
                if fields.len() != 4 || fields[1] != "group2" {
                    return Err("Malformed merit category".into());
                }
                let job = Job::ALL
                    .into_iter()
                    .find(|job| job_matches(fields[2], *job))
                    .ok_or("Unknown merit category job")?;
                let cap: u8 = fields[3]
                    .strip_prefix("cap")
                    .ok_or("Missing merit category cap")?
                    .parse()
                    .map_err(|_| "Invalid merit category cap")?;
                let expected = Group2::EVERY.iter().filter(|r| r.job() == job).count();
                if usize::from(cap) != expected || categories.iter().any(|c| c.job == job) {
                    return Err("Merit category cap or duplicate differs from its rows".into());
                }
                categories.push(Category { job, cap });
            }
            "row" => {
                if fields.len() < 6 {
                    return Err("Malformed merit row".into());
                }
                let row = Group2::from_key(fields[1]).ok_or("Unknown merit row")?;
                let job = Job::ALL
                    .into_iter()
                    .find(|job| job_matches(fields[2], *job))
                    .ok_or("Unknown merit row job")?;
                if job != row.job() {
                    return Err("Merit row job differs from its definition".into());
                }
                let ability = match fields[3] {
                    "ability" => true,
                    "trait" => false,
                    _ => return Err("Unknown merit row kind".into()),
                };
                if ability != row.is_ability() {
                    return Err("Merit row kind differs from its definition".into());
                }
                let mut entry = Row {
                    row,
                    cost: 0,
                    effect: Effect {
                        kind: row.effect_kind(),
                        value: 0,
                    },
                    recast: 0,
                    duration: 0,
                    hp_cost: 0,
                    mp_price: 0,
                };
                let mut effect = None;
                let mut cost = None;
                for token in &fields[4..] {
                    if let Some(v) = token.strip_prefix("recast") {
                        entry.recast = v.parse().map_err(|_| "Invalid merit recast")?;
                    } else if let Some(v) = token.strip_prefix("duration") {
                        entry.duration = v.parse().map_err(|_| "Invalid merit duration")?;
                    } else if let Some(v) = token.strip_prefix("cost") {
                        if cost.is_some() {
                            return Err("Duplicate merit cost".into());
                        }
                        cost = Some(v.parse::<u8>().map_err(|_| "Invalid merit cost")?);
                    } else if let Some(v) = token.strip_prefix("hp-cost") {
                        entry.hp_cost = v.parse().map_err(|_| "Invalid merit HP cost")?;
                    } else if let Some(v) = token.strip_prefix("mp-price") {
                        entry.mp_price = v.parse().map_err(|_| "Invalid merit MP price")?;
                    } else {
                        let kind =
                            token.trim_start_matches(|c: char| c.is_ascii_alphabetic() || c == '-');
                        let name = &token[..token.len() - kind.len()];
                        let value: u16 = kind.parse().map_err(|_| "Invalid merit magnitude")?;
                        if effect.is_some() {
                            return Err("Duplicate merit effect".into());
                        }
                        effect = Some(parse_kind(name, row.effect_kind(), value)?);
                    }
                }
                entry.effect = effect.ok_or("Merit row has no effect")?;
                if cost != Some(ROW_COST) || rows.iter().any(|r| r.row == row) {
                    return Err("Invalid or duplicate merit row".into());
                }
                entry.cost = ROW_COST;
                if (entry.recast > 0) != ability || entry.recast > 3600 {
                    return Err("Merit recast does not match its row kind".into());
                }
                if (entry.duration > 0) != row.windowed() || entry.duration > 18000 {
                    return Err("Merit window does not match its row".into());
                }
                let hp = matches!(row, Group2::Martyr);
                let mp = matches!(row, Group2::Devotion);
                if (entry.hp_cost > 0) != hp
                    || entry.hp_cost > 100
                    || (entry.mp_price > 0) != mp
                    || entry.mp_price > 999
                {
                    return Err("Merit price does not match its row".into());
                }
                rows.push(entry);
            }
            _ => return Err("Unknown merit line".into()),
        }
    }
    let owned = Job::ALL
        .into_iter()
        .filter(|job| Group2::EVERY.iter().any(|row| row.job() == *job))
        .count();
    if !record || categories.len() != owned {
        return Err("Merit source is incomplete".into());
    }
    if rows.len() != Group2::EVERY.len()
        || Group2::EVERY
            .into_iter()
            .any(|r| !rows.iter().any(|e| e.row == r))
    {
        return Err("Merit rows are incomplete".into());
    }
    Ok(rows)
}

pub fn tables() -> &'static [Row] {
    static ROWS: std::sync::OnceLock<Vec<Row>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| parse_body(&complete_source()).expect("validated merits"))
}

pub const COMPLETE_SOURCE: &str = include_str!("../content/campaign/complete-merits.txt");
fn complete_source() -> String {
    let mut s = SOURCE
        .replace("category group2 WHM cap2", "category group2 WHM cap4")
        .replace(
            "category group2 RDM cap3",
            "category group2 RDM cap6\ncategory group2 BLM cap6",
        );
    s.push_str(COMPLETE_SOURCE);
    s
}
fn lifetime_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"earned-merits-lifetime-v3:carried-cap30".as_slice(),
            &complete_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub fn complete_identity() -> u64 {
    crate::area::fingerprint(complete_source().as_bytes())
}
pub fn validate_definition() -> Result<(), String> {
    parse_body(&complete_source()).map(|_| ())
}

pub fn identity() -> u64 {
    let mut bytes = b"own-merits-v1".to_vec();
    bytes.extend(SOURCE.as_bytes());
    crate::area::fingerprint(&bytes)
}

/// Identity of the immediately preceding fifteen-row book with Slow II but no
/// Paralyze II. Older allocation identities remain readable below.
pub fn previous_identity() -> u64 {
    let previous_source = SOURCE
        .replace("category group2 RDM cap3\n", "category group2 RDM cap2\n")
        .replace("row paralyzeii RDM trait cost1 value1\n", "")
        .replace(
            "policy group-two-paralyzeii RDM-only earned-main75-point-allocation-authorizes-paralyze-ii authored-offline-effect\n",
            "",
        );
    let mut bytes = b"own-merits-v1".to_vec();
    bytes.extend(previous_source.as_bytes());
    crate::area::fingerprint(&bytes)
}
/// Identity of the v58 fourteen-row book with Dia III but no Slow II/Paralyze II.
pub(crate) fn older_identity() -> u64 {
    let previous_source = SOURCE
        .replace("category group2 RDM cap2\n", "category group2 RDM cap1\n")
        .replace("category group2 RDM cap3\n", "category group2 RDM cap1\n")
        .replace("row paralyzeii RDM trait cost1 value1\n", "")
        .replace("row slowii RDM trait cost1 value1\n", "")
        .replace(
            "policy group-two-slowii RDM-only earned-main75-point-allocation-authorizes-slow-ii authored-offline-effect\n",
            "",
        )
        .replace(
            "policy group-two-paralyzeii RDM-only earned-main75-point-allocation-authorizes-paralyze-ii authored-offline-effect\n",
            "",
        );
    let mut bytes = b"own-merits-v1".to_vec();
    bytes.extend(previous_source.as_bytes());
    crate::area::fingerprint(&bytes)
}
/// The pre-Dia-III earned-merit predecessor contains thirteen Group-2 rows.
pub(crate) fn oldest_identity() -> u64 {
    let previous_source = SOURCE
        .replace("category group2 RDM cap3\n", "")
        .replace("row paralyzeii RDM trait cost1 value1\n", "")
        .replace("row slowii RDM trait cost1 value1\n", "")
        .replace("row diaiii RDM trait cost1 value1\n", "")
        .replace(
            "policy group-two-paralyzeii RDM-only earned-main75-point-allocation-authorizes-paralyze-ii authored-offline-effect\n",
            "",
        )
        .replace(
            "policy group-two-slowii RDM-only earned-main75-point-allocation-authorizes-slow-ii authored-offline-effect\n",
            "",
        )
        .replace(
            "policy group-two-diaiii RDM-only earned-main75-point-allocation-authorizes-dia-iii authored-offline-effect\n",
            "",
        );
    let mut bytes = b"own-merits-v1".to_vec();
    bytes.extend(previous_source.as_bytes());
    crate::area::fingerprint(&bytes)
}

pub fn entry(row: Group2) -> &'static Row {
    tables()
        .iter()
        .find(|e| e.row == row)
        .expect("validated merit row")
}

/// Rows of one job's group-2 category.
pub fn category(job: Job) -> impl Iterator<Item = &'static Row> {
    tables().iter().filter(move |e| e.row.job() == job)
}

/// One allocation of this row by the current main job at the earned cap.
pub fn allocated(career: Career, book: Book, row: Group2) -> bool {
    book.allocated(row)
        && career.main() == Some(row.job())
        && crate::melee_skills::career_level(career) >= LEVEL
}

/// Whether this victory's discarded EXP earns merit points. Only level-75 play
/// does: the main job must have reached the earned cap and the cap in force must
/// itself be that cap, so a career at the level-50 shippable cap banks nothing.
pub fn earning(career: Career, rules: &crate::jobs::Rules) -> bool {
    rules.level_cap() == LEVEL
        || career
            .main()
            .and_then(|job| career.progress(job, rules).ok())
            .is_some_and(|progress| progress.level >= LEVEL)
}

pub fn percent(career: Career, book: Book, row: Group2) -> u16 {
    match allocated(career, book, row).then(|| entry(row).effect) {
        Some(Effect {
            kind: Kind::Percent,
            value,
        }) => value,
        _ => 0,
    }
}

fn scale_up(base: u16, percent: u16) -> u16 {
    ((u32::from(base) * u32::from(100 + percent)) / 100).min(u32::from(u16::MAX)) as u16
}

fn share(value: u16, percent: u16) -> u16 {
    ((u32::from(value) * u32::from(percent)) / 100) as u16
}

/// Savagery: the weapon skill's own WSC/fTP base, before defenses.
pub fn weapon_skill_base(career: Career, book: Book, damage: u16) -> u16 {
    scale_up(damage, percent(career, book, Group2::Savagery))
}

/// Warrior's Charge: the resolved weapon-skill damage, spent once armed.
pub fn weapon_skill_damage(career: Career, book: &mut Book, damage: u16) -> u16 {
    if !book.take_armed(Group2::WarriorsCharge) {
        return damage;
    }
    scale_up(damage, percent(career, *book, Group2::WarriorsCharge))
}

/// Assassin's Charge: the resolved ordinary strike, spent once armed.
pub fn strike_damage(career: Career, book: &mut Book, damage: u16) -> u16 {
    if !book.take_armed(Group2::AssassinsCharge) {
        return damage;
    }
    scale_up(damage, percent(career, *book, Group2::AssassinsCharge))
}

/// Penance: the counter's ordinary strike value.
pub fn counter_damage(career: Career, book: Book, damage: u16) -> u16 {
    scale_up(damage, percent(career, book, Group2::Penance))
}

/// Aggressive Aim: added to the ranged accuracy total.
pub fn ranged_accuracy(career: Career, book: Book) -> u16 {
    match allocated(career, book, Group2::AggressiveAim)
        .then(|| entry(Group2::AggressiveAim).effect)
    {
        Some(Effect {
            kind: Kind::Accuracy,
            value,
        }) => value,
        _ => 0,
    }
}

/// Formless Strikes: hand-to-hand accuracy while its window holds. A blunt
/// classification is the authored hand-to-hand pair, not a resistance claim.
pub fn hand_to_hand_accuracy(career: Career, book: Book, hand_to_hand: bool) -> u8 {
    let row = Group2::FormlessStrikes;
    let armed = allocated(career, book, row) && book.window(row) > 0 && hand_to_hand;
    match armed.then(|| entry(row).effect) {
        Some(Effect {
            kind: Kind::Accuracy,
            value,
        }) => value.min(u16::from(u8::MAX)) as u8,
        _ => 0,
    }
}

/// Mantra: the Chakra heal while its window holds.
pub fn mantra_heal(career: Career, book: Book, amount: u16) -> u16 {
    let row = Group2::Mantra;
    if !allocated(career, book, row) || book.window(row) == 0 {
        return amount;
    }
    scale_up(amount, percent(career, book, row))
}

/// Invigorate: the TP an outgoing hit returns.
pub fn tp_gain(career: Career, book: Book, tp: u16, outgoing: bool) -> u16 {
    if !outgoing {
        return tp;
    }
    scale_up(tp, percent(career, book, Group2::Invigorate))
}

/// Feint: the authored evasion-down window it applies to its target.
pub fn feint_ticks(career: Career, book: Book) -> u16 {
    if !allocated(career, book, Group2::Feint) {
        return 0;
    }
    entry(Group2::Feint).duration
}

/// Aura Steal: the authored window a successful steal strips from its target.
pub fn aura_ticks(career: Career, book: Book) -> u16 {
    if !allocated(career, book, Group2::AuraSteal) {
        return 0;
    }
    entry(Group2::AuraSteal).duration
}

/// Tomahawk: the authored thrown-strike damage.
pub fn tomahawk_damage(career: Career, book: Book) -> u16 {
    match allocated(career, book, Group2::Tomahawk).then(|| entry(Group2::Tomahawk).effect) {
        Some(Effect {
            kind: Kind::Value,
            value,
        }) => value,
        _ => 0,
    }
}

/// Martyr: (HP the player pays, HP each living companion receives) from the
/// player's own maximum HP, or None without the allocation.
pub fn martyr(career: Career, book: Book, player_cap: u16) -> Option<(u16, u16)> {
    let row = Group2::Martyr;
    if !allocated(career, book, row) {
        return None;
    }
    let definition = entry(row);
    let cost = share(player_cap, u16::from(definition.hp_cost));
    let heal = share(player_cap, definition.effect.value);
    (cost > 0 && heal > 0).then_some((cost, heal))
}

/// Devotion: (MP the player pays, MP each living companion receives).
pub fn devotion(career: Career, book: Book) -> Option<(u16, u16)> {
    let row = Group2::Devotion;
    if !allocated(career, book, row) {
        return None;
    }
    let definition = entry(row);
    (definition.mp_price > 0).then_some((definition.mp_price, definition.effect.value))
}

/// One authored rate step: `excess` post-cap EXP becomes points and a retained
/// remainder, and the pool cap discards everything past it.
pub fn points_for_excess(partial: u32, excess: u32) -> (u32, u32) {
    let total = partial.saturating_add(excess);
    (total / POINTS_PER_EXCESS, total % POINTS_PER_EXCESS)
}

/// Read-only presentation for the ordinary merit page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowView {
    pub row: Group2,
    pub job: Job,
    pub ability: bool,
    pub effect: Effect,
    pub allocated: bool,
    pub active: bool,
    pub reason: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub earned: u32,
    pub spent: u32,
    pub available: u32,
    pub partial: u32,
    /// One row per authored group-2 row, in definition order.
    pub rows: [RowView; Group2::EVERY.len()],
}

/// Spendable/blocked reason for one row, without mutating anything. The same
/// predicate backs the ordinary command, so the page and the authority agree.
pub fn spend_reason(career: Career, book: Book, row: Group2) -> Option<&'static str> {
    if book.retail.active() && row.retail_key().is_some() {
        return Some("Raise this merit in the merit menu");
    }
    if career.main() != Some(row.job()) {
        return Some("Merits apply to the main job only");
    }
    if crate::melee_skills::career_level(career) < LEVEL {
        return Some("Main job must reach the earned level cap");
    }
    if book.allocated(row) {
        return Some("Already allocated");
    }
    // re794: with retail merits the spell rows cost nothing (LandSandBoat
    // teaches them at job level 75); the home station stands in for the scroll.
    if !book.retail.active() && book.points() < u32::from(entry(row).cost) {
        return Some("Not enough merit points");
    }
    None
}

pub fn summary(career: Career, book: Book) -> Summary {
    Summary {
        earned: book.earned(),
        spent: book.spent(),
        available: book.points(),
        partial: book.partial(),
        rows: std::array::from_fn(|i| {
            let row = Group2::EVERY[i];
            RowView {
                row,
                job: row.job(),
                ability: row.is_ability(),
                effect: entry(row).effect,
                allocated: book.allocated(row),
                active: allocated(career, book, row),
                reason: spend_reason(career, book, row),
            }
        }),
    }
}

/// Earned points, per-row allocations and the authored timers. This is the
/// module's own record; nothing here is written to a save yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    points: u32,
    earned: u32,
    partial: u32,
    allocations: u32,
    armed: u16,
    respecs: u16,
    windows: [u16; ABILITIES],
    recasts: [u16; ABILITIES],
    /// re794: the retail merits (RMT1). Once active, the authored pool is
    /// retired: the ability rows mirror the retail ranks
    /// ([`Self::project_retail`]) and the record keeps `earned == spent`.
    pub retail: crate::retail_merits::Ledger,
    /// re799: the retail job points (JPT1), saved in their own record.
    pub job_points: crate::job_points::Ledger,
}

const ARMED_MASK: u16 = (1 << ABILITIES) - 1;

impl Book {
    pub fn points(self) -> u32 {
        self.points
    }
    pub fn earned(self) -> u32 {
        self.earned
    }
    /// Lifetime earning can exceed the carried-point cap after allocations.
    pub fn lifetime_format(self) -> bool {
        self.earned > POOL_CAP
    }
    pub fn partial(self) -> u32 {
        self.partial
    }
    pub fn respecs(self) -> u16 {
        self.respecs
    }
    /// True when the earned record differs from the empty record an older save
    /// revision wrote, which encodes as an all-zero extent.
    pub fn used(self) -> bool {
        // re794: the retail ledger has its own record (RMT1); re799: the
        // job points theirs (JPT1).
        Self {
            retail: Default::default(),
            job_points: Default::default(),
            ..self
        } != Self::default()
    }
    pub fn allocated(self, row: Group2) -> bool {
        self.allocations & (1 << (row as u8 - 1)) != 0
    }
    pub fn spent(self) -> u32 {
        self.allocations.count_ones() * u32::from(ROW_COST)
    }
    /// Points of one job's category that are allocated.
    pub fn spent_for(self, job: Job) -> u32 {
        Group2::EVERY
            .into_iter()
            .filter(|r| r.job() == job && self.allocated(*r))
            .count() as u32
    }
    pub fn armed(self, row: Group2) -> bool {
        row.ability_index()
            .is_some_and(|i| self.armed & (1 << i) != 0)
    }
    pub fn window(self, row: Group2) -> u16 {
        row.ability_index()
            .and_then(|i| self.windows.get(i).copied())
            .unwrap_or(0)
    }
    pub fn recast(self, row: Group2) -> u16 {
        row.ability_index()
            .and_then(|i| self.recasts.get(i).copied())
            .unwrap_or(0)
    }
    /// The only way points arrive: EXP the cap would discard at the earned cap.
    pub fn earn(&mut self, excess: u32) -> u32 {
        let (points, partial) = points_for_excess(self.partial, excess);
        if self.points >= POOL_CAP {
            self.partial = 0;
            return 0;
        }
        let granted = points.min(POOL_CAP - self.points);
        self.points += granted;
        self.earned = self.earned.saturating_add(granted);
        self.partial = if self.points == POOL_CAP { 0 } else { partial };
        granted
    }
    /// One point into one row of the current main job, at the earned cap.
    pub fn spend(&mut self, career: Career, row: Group2) -> Result<bool, String> {
        if let Some(reason) = spend_reason(career, *self, row) {
            return Err(reason.into());
        }
        if self.retail.active() {
            self.allocations |= 1 << (row as u8 - 1);
            self.normalize_retail();
            return Ok(true);
        }
        self.points -= u32::from(entry(row).cost);
        self.allocations |= 1 << (row as u8 - 1);
        Ok(true)
    }
    /// re794: the ability rows follow the retail ranks; spell rows keep their
    /// allocation. Keeps the retired authored pool canonical (no points,
    /// `earned == spent`) so the MRT1 record stays valid.
    pub fn project_retail(&mut self) {
        if !self.retail.active() {
            return;
        }
        for row in Group2::EVERY {
            if let Some(key) = row.retail_key() {
                let bit = 1 << (row as u8 - 1);
                if self.retail.rank_of(key) > 0 {
                    self.allocations |= bit;
                } else {
                    self.allocations &= !bit;
                }
            }
        }
        self.normalize_retail();
    }
    /// re794: drop the mirrored ability rows before the MRT1 record is
    /// written (they are projected again when the save is read).
    pub fn strip_retail(&mut self) {
        if !self.retail.active() {
            return;
        }
        for row in Group2::EVERY {
            if row.retail_key().is_some() {
                self.allocations &= !(1 << (row as u8 - 1));
            }
        }
        self.normalize_retail();
    }
    fn normalize_retail(&mut self) {
        self.points = 0;
        self.partial = 0;
        self.respecs = 0;
        self.earned = self.spent();
    }
    /// re794: the save upgrade retires the authored pool: what it held and
    /// what its rows cost (one point each) are returned as `refund`; every
    /// allocation but the spell rows is cleared.
    pub fn retire_authored(&mut self) -> u32 {
        let spell_bits = Group2::EVERY
            .into_iter()
            .filter(|r| r.retail_key().is_none())
            .fold(0u32, |m, r| m | 1 << (r as u8 - 1));
        let kept = self.allocations & spell_bits;
        let refund =
            self.points + (self.allocations & !spell_bits).count_ones() * u32::from(ROW_COST);
        self.allocations = kept;
        self.armed = 0;
        self.windows = [0; ABILITIES];
        self.retail.activate();
        self.normalize_retail();
        refund
    }
    /// One earned point out of the pool for an earned sink that is not a
    /// group-2 row. The sink owns its own job/level gate; this only refuses an
    /// empty pool, so no caller can mint a point.
    pub fn spend_point(&mut self) -> Result<u32, String> {
        if self.points < u32::from(ROW_COST) {
            return Err("Not enough merit points".into());
        }
        self.points -= u32::from(ROW_COST);
        Ok(self.points)
    }
    /// Return points held by an independently persisted allocation book.
    pub fn refund_points(&mut self, count: u32) -> Result<u32, String> {
        self.validate()?;
        let restored = count.min(POOL_CAP - self.points);
        self.points += restored;
        self.validate()?;
        Ok(restored)
    }
    /// Refund every allocation of the current main job. Other jobs keep theirs.
    pub fn respec(&mut self, career: Career) -> Result<u32, String> {
        let job = career.main().ok_or("Merits require an earned main job")?;
        if crate::melee_skills::career_level(career) < LEVEL {
            return Err("Main job must reach the earned level cap".into());
        }
        let mut refunded = 0;
        for row in Group2::EVERY.into_iter().filter(|r| r.job() == job) {
            if self.allocated(row) {
                self.allocations &= !(1 << (row as u8 - 1));
                refunded += u32::from(entry(row).cost);
            }
        }
        self.points = (self.points + refunded).min(POOL_CAP);
        self.respecs += 1;
        Ok(refunded)
    }
    /// Arm a one-shot row. False when the row holds no arm or is already armed.
    pub fn arm(&mut self, row: Group2) -> bool {
        let Some(index) = row.ability_index() else {
            return false;
        };
        if self.armed & (1 << index) != 0 {
            return false;
        }
        self.armed |= 1 << index;
        true
    }
    pub fn take_armed(&mut self, row: Group2) -> bool {
        let Some(index) = row.ability_index() else {
            return false;
        };
        let armed = self.armed & (1 << index) != 0;
        self.armed &= !(1 << index);
        armed
    }
    /// Start a row's window. False when the row has no window or time remains.
    pub fn start_window(&mut self, row: Group2) -> bool {
        let Some(index) = row.ability_index() else {
            return false;
        };
        if self.windows[index] > 0 {
            return false;
        }
        self.windows[index] = entry(row).duration;
        true
    }
    pub fn start_recast(&mut self, row: Group2) -> bool {
        let Some(index) = row.ability_index() else {
            return false;
        };
        self.recasts[index] = entry(row).recast;
        true
    }
    pub fn tick(&mut self) {
        for value in &mut self.windows {
            *value = value.saturating_sub(1);
        }
        for value in &mut self.recasts {
            *value = value.saturating_sub(1);
        }
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        for n in &mut self.recasts {
            crate::ability_wait::cut(n, extra);
        }
    }
    /// Losing the job or the level clears every timed effect but keeps points
    /// and allocations, exactly as a job change does elsewhere in the campaign.
    pub fn reconcile(&mut self, career: Career) {
        let main = career.main();
        let active = main.is_some() && crate::melee_skills::career_level(career) >= LEVEL;
        let owned = Group2::ABILITY
            .into_iter()
            .filter(|row| self.armed(*row) || self.window(*row) > 0)
            .all(|row| Some(row.job()) == main);
        if !active || !owned {
            self.armed = 0;
            self.windows = [0; ABILITIES];
        }
    }
    pub fn validate(self) -> Result<(), String> {
        validate_definition()?;
        let timers_ok = Group2::ABILITY.into_iter().enumerate().all(|(i, row)| {
            self.windows[i] <= entry(row).duration
                && (self.windows[i] == 0 || entry(row).duration > 0)
                && self.recasts[i] <= entry(row).recast
        });
        if self.points > POOL_CAP
            || self.partial >= POINTS_PER_EXCESS
            || u64::from(self.points) + u64::from(self.spent()) > u64::from(self.earned)
            || self.allocations >> Group2::EVERY.len() != 0
            || self.armed & !ARMED_MASK != 0
            || !timers_ok
        {
            return Err("Invalid merit record; preserve save".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(b"MRT1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16..20].copy_from_slice(&self.points.to_le_bytes());
        b[20..24].copy_from_slice(&self.earned.to_le_bytes());
        b[24..28].copy_from_slice(&self.partial.to_le_bytes());
        b[28..30].copy_from_slice(&(self.allocations as u16).to_le_bytes());
        if self.allocations > u32::from(u16::MAX) {
            b[..4].copy_from_slice(b"MRT2");
            b[4..8].copy_from_slice(&2u32.to_le_bytes());
            b[8..16].copy_from_slice(&complete_identity().to_le_bytes());
            b[24..26].copy_from_slice(&(self.partial as u16).to_le_bytes());
            b[26..30].copy_from_slice(&self.allocations.to_le_bytes());
        }
        if self.lifetime_format() {
            b[..4].copy_from_slice(b"MRT3");
            b[4..8].copy_from_slice(&3u32.to_le_bytes());
            b[8..16].copy_from_slice(&lifetime_identity().to_le_bytes());
            b[24..26].copy_from_slice(&(self.partial as u16).to_le_bytes());
            b[26..30].copy_from_slice(&self.allocations.to_le_bytes());
        }
        b[30..32].copy_from_slice(&self.armed.to_le_bytes());
        b[32..34].copy_from_slice(&self.respecs.to_le_bytes());
        for (i, value) in self.windows.iter().enumerate() {
            b[34 + i * 2..36 + i * 2].copy_from_slice(&value.to_le_bytes());
        }
        for (i, value) in self.recasts.iter().enumerate() {
            b[50 + i * 2..52 + i * 2].copy_from_slice(&value.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        validate_definition()?;
        if b.len() != RECORD_SIZE {
            return Err("Unknown merit extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        let prior_identity = b[8..16] == previous_identity().to_le_bytes()
            || b[8..16] == older_identity().to_le_bytes()
            || b[8..16] == oldest_identity().to_le_bytes();
        let lifetime = &b[..4] == b"MRT3"
            && b[4..8] == 3u32.to_le_bytes()
            && b[8..16] == lifetime_identity().to_le_bytes();
        let complete = lifetime
            || &b[..4] == b"MRT2"
                && b[4..8] == 2u32.to_le_bytes()
                && b[8..16] == complete_identity().to_le_bytes();
        if !complete
            && (&b[..4] != b"MRT1"
                || b[4..8] != 1u32.to_le_bytes()
                || (b[8..16] != identity().to_le_bytes() && !prior_identity))
        {
            return Err("Unknown merit revision/source; preserve save".into());
        }
        let word = |at: usize| u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
        let pair = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        let book = Self {
            points: word(16),
            earned: word(20),
            partial: if complete {
                u32::from(pair(24))
            } else {
                word(24)
            },
            allocations: if complete {
                word(26)
            } else {
                u32::from(pair(28))
            },
            armed: pair(30),
            respecs: pair(32),
            windows: std::array::from_fn(|i| pair(34 + i * 2)),
            recasts: std::array::from_fn(|i| pair(50 + i * 2)),
            retail: Default::default(),
            job_points: Default::default(),
        };
        book.validate()?;
        let mut canonical = book.encode();
        if prior_identity {
            canonical[8..16].copy_from_slice(&b[8..16]);
        }
        if canonical[..RECORD_SIZE] != *b {
            return Err("Noncanonical merit encoding".into());
        }
        Ok(book)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifetime_merits_replenish_a_spent_pool_without_invalidating_earned_progress() {
        let mut book = Book::default();
        book.earn(POOL_CAP * POINTS_PER_EXCESS);
        let legacy = book.encode();
        assert_eq!(&legacy[..4], b"MRT1");
        book.spend_point().unwrap();
        assert_eq!(book.earn(POINTS_PER_EXCESS), 1);
        assert_eq!(book.points(), POOL_CAP);
        assert_eq!(book.earned(), POOL_CAP + 1);
        book.validate().unwrap();
        let bytes = book.encode();
        assert_eq!(&bytes[..4], b"MRT3");
        assert_eq!(Book::decode(&bytes).unwrap(), book);
        assert_eq!(Book::decode(&legacy).unwrap().encode(), legacy);
        let mut malformed = bytes;
        malformed[16..20].copy_from_slice(&(POOL_CAP + 1).to_le_bytes());
        assert!(Book::decode(&malformed).is_err());
    }

    /// Reach an ordinary level under the campaign's current cap.
    fn reach(career: &mut Career, level: u8) {
        let progression = crate::campaign::progression().unwrap();
        let rules = crate::job_content::rules_for(*career).unwrap();
        let target = progression.threshold(level).unwrap();
        let current = progression
            .threshold(crate::melee_skills::career_level(*career))
            .unwrap();
        career.award(target - current, rules).unwrap();
    }
    /// The earned level-75 main job the group-2 gate requires.
    fn maxed(job: Job) -> Career {
        let mut career =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
        reach(&mut career, 15);
        for unlock in [
            Career::unlock_first_limit_break,
            Career::unlock_mountains,
            Career::unlock_crests,
            Career::unlock_clouds,
            Career::unlock_stars,
        ] {
            unlock(&mut career).unwrap();
        }
        reach(&mut career, LEVEL);
        career
    }
    fn allocated_book(job: Job, rows: &[Group2]) -> Book {
        let career = maxed(job);
        let mut book = Book::default();
        book.earn(POINTS_PER_EXCESS * 30);
        for row in rows {
            book.spend(career, *row).unwrap();
        }
        book
    }

    #[test]
    fn definition_is_strict_and_matches_the_policy() {
        validate_definition().unwrap();
        assert_eq!(tables().len(), Group2::EVERY.len());
        for row in Group2::EVERY {
            let e = entry(row);
            assert_eq!(e.cost, ROW_COST);
            assert_eq!(e.effect.kind, row.effect_kind());
            assert_eq!(e.recast > 0, row.is_ability());
            assert_eq!(e.duration > 0, row.windowed());
        }
        assert_eq!(
            Job::ALL.map(|job| category(job).count()),
            [4, 4, 4, 6, 6, 3]
        );
        let bad = |body: &str| parse_body(&format!("FFXI_MERITS 1\n{body}\n"));
        // A missing row, a duplicate row and an unknown row all fail.
        assert!(bad("row warriorscharge WAR ability recast300 cost1 percent30").is_err());
        assert!(bad(
            "record MRT1 revision1 group2-and-group1 earned-not-granted no-retail-numbers\n\
             category group2 WAR cap4\ncategory group2 MNK cap4\n\
             category group2 WHM cap2\ncategory group2 THF cap3\n\
             row warriorscharge WAR ability recast300 cost1 percent30\n\
             row warriorscharge WAR ability recast300 cost1 percent30\n"
        )
        .is_err());
        assert!(bad("row vanish WAR ability recast300 cost1 percent30").is_err());
        // A row must keep its own job, kind, effect, recast and window.
        let full = SOURCE.lines().skip(1).collect::<Vec<_>>();
        let replace = |needle: &str, replacement: &str| {
            parse_body(&full.join("\n").replace(needle, replacement))
        };
        assert!(replace("warriorscharge WAR ability", "warriorscharge MNK ability").is_err());
        assert!(replace("savagery WAR trait", "savagery WAR ability").is_err());
        assert!(replace(
            "savagery WAR trait cost1 percent15",
            "savagery WAR trait cost2 percent15"
        )
        .is_err());
        assert!(replace(
            "savagery WAR trait cost1 percent15",
            "savagery WAR trait cost1 value15"
        )
        .is_err());
        assert!(replace("percent15", "percent0").is_err());
        assert!(replace("percent15", "percent150").is_err());
        assert!(replace("value150", "value1500").is_err());
        assert!(replace(
            "row mantra MNK ability recast300 duration1800",
            "row mantra MNK ability recast300"
        )
        .is_err());
        assert!(replace(
            "row tomahawk WAR ability recast180",
            "row tomahawk WAR ability duration180"
        )
        .is_err());
        assert!(replace("category group2 WHM cap2", "category group2 WHM cap3").is_err());
        assert!(replace(
            "row martyr WHM ability recast600 cost1 percent20 hp-cost10",
            "row martyr WHM ability recast600 cost1 percent20"
        )
        .is_err());
        // The authored policy lines and the code agree.
        for needle in [
            "points-per-post-cap-exp10000",
            "pool-cap30",
            "per-row-cost1",
            "category group2 WAR cap4",
            "category group2 MNK cap4",
            "category group2 WHM cap2",
            "category group2 THF cap3",
            "group-two-level75",
            "earned-only-by-main75-play",
            "level50-cap-earns-nothing",
            "group-one-evasion-level75",
            "group-one-evasion cap4 plus1-evasion-skill-per-rank",
            "group-one-hp-level75",
            "group-one-hp cap8 plus10-maximum-hp-per-rank",
            "group-one-mp-level75",
            "group-one-mp cap8 plus10-maximum-mp-per-rank",
            "group-one-enhancing-level75",
            "group-one-enhancing cap8 plus3-enhancing-skill-per-rank",
            "group-one-enfeebling-level75",
            "group-one-enfeebling cap8 plus2-resist-percent-per-rank",
            "group-one-elemental-level75",
            "group-one-elemental cap8 plus2-magic-attack-percent-per-rank elemental-player-spells-only authored-values shared-across-main-jobs",
            "group-one-healing-level75",
            "group-one-healing cap8 plus2-healing-potency-percent-per-rank player-direct-heals-only authored-values shared-across-main-jobs",
            "group-one-divine-level75",
            "group-one-divine cap8 plus2-magic-attack-percent-per-rank player-banish-holy-only authored-values shared-across-main-jobs",
        ] {
            assert!(SOURCE.contains(needle), "missing policy {needle}");
        }
        assert_eq!(POINTS_PER_EXCESS, 10_000);
        assert_eq!(POOL_CAP, 30);
        assert_eq!(GROUP1_EVASION_CAP, 4);
        assert_eq!(GROUP1_EVASION_PER_RANK, 1);
        assert_eq!(GROUP1_HP_CAP, 8);
        assert_eq!(GROUP1_HP_PER_RANK, 10);
        assert_eq!(GROUP1_MP_CAP, 8);
        assert_eq!(GROUP1_MP_PER_RANK, 10);
        assert_eq!(GROUP1_ENHANCING_CAP, 8);
        assert_eq!(GROUP1_ENHANCING_SKILL_PER_RANK, 3);
        assert_eq!(GROUP1_ENFEEBLING_CAP, 8);
        assert_eq!(GROUP1_ENFEEBLING_RESIST_PERCENT_PER_RANK, 2);
        assert_eq!(GROUP1_ELEMENTAL_CAP, 8);
        assert_eq!(GROUP1_ELEMENTAL_MAGIC_ATK_PERCENT_PER_RANK, 2);
        assert_eq!(GROUP1_HEALING_CAP, 8);
        assert_eq!(GROUP1_HEALING_PERCENT_PER_RANK, 2);
        assert_eq!(GROUP1_DIVINE_CAP, 8);
        assert_eq!(GROUP1_DIVINE_MAGIC_ATK_PERCENT_PER_RANK, 2);
        // Feint and Aura Steal share the engine's one recipient-debuff field.
        assert_eq!(
            entry(Group2::Feint).effect.value,
            crate::weapon_skill_effects::EVASION_DOWN
        );
    }

    #[test]
    fn group1_evasion_uses_earned_pool_caps_atomically_and_roundtrips() {
        let mut pool = Book::default();
        let mut allocation = Group1Book::default();
        assert!(allocation.spend_evasion(&mut pool).is_err());
        assert_eq!(pool.points(), 0);
        pool.earn(POINTS_PER_EXCESS * 5);
        for _ in 0..GROUP1_EVASION_CAP {
            assert!(allocation.spend_evasion(&mut pool).unwrap());
        }
        assert_eq!(pool.points(), 1);
        assert_eq!(allocation.evasion_bonus(), 4);
        let before = (pool, allocation);
        assert!(allocation.spend_evasion(&mut pool).is_err());
        assert_eq!((pool, allocation), before, "cap refusal is atomic");
        assert_eq!(
            Group1Book::decode(&allocation.encode()).unwrap(),
            allocation
        );
        let mut bad = allocation.encode();
        bad[8] = 0x0f;
        assert!(Group1Book::decode(&bad).is_err());
        assert_eq!(allocation.respec(&mut pool).unwrap(), 4);
        assert_eq!(pool.points(), 5);
        assert_eq!(allocation, Group1Book::default());
        assert_eq!(
            Group1Book::decode(&allocation.encode()).unwrap(),
            allocation
        );
    }

    #[test]
    fn group1_hp_uses_shared_pool_changes_cap_and_reads_legacy_evasion_records() {
        let mut pool = Book::default();
        let mut allocation = Group1Book::default();
        assert!(allocation.spend_hp(&mut pool).is_err());
        pool.earn(POINTS_PER_EXCESS * u32::from(GROUP1_HP_CAP + 1));
        for _ in 0..GROUP1_HP_CAP {
            assert!(allocation.spend_hp(&mut pool).unwrap());
        }
        assert_eq!(allocation.hp_bonus(), 80);
        assert_eq!(pool.points(), 1);
        assert_eq!(
            Group1Book::decode(&allocation.encode()).unwrap(),
            allocation
        );
        let unchanged = (pool, allocation);
        assert!(allocation.spend_hp(&mut pool).is_err());
        assert_eq!((pool, allocation), unchanged, "cap refusal is atomic");
        assert_eq!(allocation.respec(&mut pool).unwrap(), 8);
        assert_eq!(pool.points(), 9);

        let mut legacy = [0; GROUP1_RECORD_SIZE];
        legacy[..4].copy_from_slice(b"G1M1");
        legacy[4..8].copy_from_slice(&1u32.to_le_bytes());
        legacy[8] = 3;
        legacy[10..14].copy_from_slice(&group1_legacy_identity().to_le_bytes()[..4]);
        assert_eq!(
            Group1Book::decode(&legacy).unwrap(),
            Group1Book {
                evasion: 3,
                hp: 0,
                mp: 0,
                enhancing: 0,
                enfeebling: 0,
                elemental: 0,
                healing: 0,
                divine: 0,
            }
        );

        let mut old_hp_record = [0; GROUP1_RECORD_SIZE];
        old_hp_record[..4].copy_from_slice(b"G1M2");
        old_hp_record[4..8].copy_from_slice(&2u32.to_le_bytes());
        old_hp_record[8] = 2;
        old_hp_record[9] = 4;
        old_hp_record[10..14].copy_from_slice(&group1_v2_identity().to_le_bytes()[..4]);
        assert_eq!(
            Group1Book::decode(&old_hp_record).unwrap(),
            Group1Book {
                evasion: 2,
                hp: 4,
                mp: 0,
                enhancing: 0,
                enfeebling: 0,
                elemental: 0,
                healing: 0,
                divine: 0,
            }
        );
    }

    #[test]
    fn group1_enhancing_merit_uses_pool_and_migrates_all_earlier_fixed_records() {
        let mut pool = Book::default();
        let mut book = Group1Book::default();
        assert!(book.spend_enhancing(&mut pool).is_err());
        pool.earn(POINTS_PER_EXCESS * u32::from(GROUP1_ENHANCING_CAP + 1));
        for _ in 0..GROUP1_ENHANCING_CAP {
            assert!(book.spend_enhancing(&mut pool).unwrap());
        }
        assert_eq!(book.enhancing_skill_bonus(), 24);
        assert_eq!(pool.points(), 1);
        let full = (pool, book);
        assert!(book.spend_enhancing(&mut pool).is_err());
        assert_eq!((pool, book), full, "cap refusal is atomic");
        assert_eq!(Group1Book::decode(&book.encode()).unwrap(), book);
        assert_eq!(book.respec(&mut pool).unwrap(), 8);

        let mut legacy_v3 = [0; GROUP1_RECORD_SIZE];
        legacy_v3[..4].copy_from_slice(b"G1M3");
        legacy_v3[4..8].copy_from_slice(&3u32.to_le_bytes());
        legacy_v3[8..11].copy_from_slice(&[2, 3, 4]);
        legacy_v3[11..16].copy_from_slice(&group1_v3_identity().to_le_bytes()[..5]);
        let migrated = Group1Book::decode(&legacy_v3).unwrap();
        assert_eq!(migrated.evasion(), 2);
        assert_eq!(migrated.hp(), 3);
        assert_eq!(migrated.mp(), 4);
        assert_eq!(migrated.enhancing(), 0);
        let new_record = migrated.encode();
        assert_eq!(&new_record[..4], b"G1M8");
        assert_eq!(Group1Book::decode(&new_record).unwrap(), migrated);

        let mut old_v4 = [0; GROUP1_RECORD_SIZE];
        old_v4[..4].copy_from_slice(b"G1M4");
        old_v4[4..8].copy_from_slice(&4u32.to_le_bytes());
        old_v4[8..12].copy_from_slice(&[1, 2, 3, 4]);
        old_v4[12..16].copy_from_slice(&group1_v4_identity().to_le_bytes()[..4]);
        let mut migrated = Group1Book::decode(&old_v4).unwrap();
        assert_eq!(migrated.enhancing(), 4);
        assert_eq!(migrated.enfeebling(), 0);

        // G1M5 remains readable after G1M6 adds the sixth rank nibble.
        let mut old_v5 = [0; GROUP1_RECORD_SIZE];
        old_v5[..4].copy_from_slice(b"G1M5");
        old_v5[4..8].copy_from_slice(&5u32.to_le_bytes());
        let packed_v5 = 1u32 | (2 << 4) | (3 << 8) | (4 << 12) | (5 << 16);
        old_v5[8..12].copy_from_slice(&packed_v5.to_le_bytes());
        old_v5[12..16].copy_from_slice(&group1_v5_identity().to_le_bytes()[..4]);
        migrated = Group1Book::decode(&old_v5).unwrap();
        assert_eq!(migrated.evasion(), 1);
        assert_eq!(migrated.hp(), 2);
        assert_eq!(migrated.mp(), 3);
        assert_eq!(migrated.enhancing(), 4);
        assert_eq!(migrated.enfeebling(), 5);
        assert_eq!(migrated.elemental(), 0);
        assert_eq!(&migrated.encode()[..4], b"G1M8");
        let mut old_v6 = [0; GROUP1_RECORD_SIZE];
        old_v6[..4].copy_from_slice(b"G1M6");
        old_v6[4..8].copy_from_slice(&6u32.to_le_bytes());
        let packed_v6 = 1u32 | (2 << 4) | (3 << 8) | (4 << 12) | (5 << 16) | (6 << 20);
        old_v6[8..12].copy_from_slice(&packed_v6.to_le_bytes());
        old_v6[12..16].copy_from_slice(&group1_v6_identity().to_le_bytes()[..4]);
        migrated = Group1Book::decode(&old_v6).unwrap();
        assert_eq!(migrated.elemental(), 6);
        assert_eq!(migrated.healing(), 0);
        assert_eq!(&migrated.encode()[..4], b"G1M8");
        let mut old_v7 = [0; GROUP1_RECORD_SIZE];
        old_v7[..4].copy_from_slice(b"G1M7");
        old_v7[4..8].copy_from_slice(&7u32.to_le_bytes());
        let packed_v7 = 1u32 | (2 << 4) | (3 << 8) | (4 << 12) | (5 << 16) | (6 << 20) | (7 << 24);
        old_v7[8..12].copy_from_slice(&packed_v7.to_le_bytes());
        old_v7[12..16].copy_from_slice(&group1_v7_identity().to_le_bytes()[..4]);
        migrated = Group1Book::decode(&old_v7).unwrap();
        assert_eq!(migrated.healing(), 7);
        assert_eq!(migrated.divine(), 0);
        assert_eq!(&migrated.encode()[..4], b"G1M8");
        migrated = Group1Book::default();

        pool.earn(POINTS_PER_EXCESS * u32::from(GROUP1_ENFEEBLING_CAP + 1));
        for _ in 0..GROUP1_ENFEEBLING_CAP {
            assert!(migrated.spend_enfeebling(&mut pool).unwrap());
        }
        assert_eq!(migrated.enfeebling_resist_bonus(), 16);
        assert_eq!(Group1Book::decode(&migrated.encode()).unwrap(), migrated);

        pool.earn(POINTS_PER_EXCESS * u32::from(GROUP1_ELEMENTAL_CAP + 1));
        for _ in 0..GROUP1_ELEMENTAL_CAP {
            assert!(migrated.spend_elemental(&mut pool).unwrap());
        }
        assert_eq!(migrated.elemental_magic_atk_bonus(), 16);
        assert_eq!(Group1Book::decode(&migrated.encode()).unwrap(), migrated);

        pool.earn(POINTS_PER_EXCESS * u32::from(GROUP1_HEALING_CAP + 1));
        for _ in 0..GROUP1_HEALING_CAP {
            assert!(migrated.spend_healing(&mut pool).unwrap());
        }
        assert_eq!(migrated.healing_potency_bonus(), 16);
        let full = (pool, migrated);
        assert!(migrated.spend_healing(&mut pool).is_err());
        assert_eq!((pool, migrated), full, "cap refusal is atomic");
        assert_eq!(migrated.respec(&mut pool).unwrap(), 24);
        assert_eq!(migrated.healing_potency_bonus(), 0);
        assert_eq!(Group1Book::decode(&migrated.encode()).unwrap(), migrated);

        pool.earn(POINTS_PER_EXCESS * u32::from(GROUP1_DIVINE_CAP + 1));
        for _ in 0..GROUP1_DIVINE_CAP {
            assert!(migrated.spend_divine(&mut pool).unwrap());
        }
        assert_eq!(migrated.divine_magic_atk_bonus(), 16);
        assert_eq!(Group1Book::decode(&migrated.encode()).unwrap(), migrated);
    }

    #[test]
    fn points_come_only_from_post_cap_excess() {
        let mut book = Book::default();
        assert_eq!(book.earn(9_999), 0);
        assert_eq!((book.points(), book.partial()), (0, 9_999));
        // The remainder carries, so two half-point grants earn one point.
        assert_eq!(book.earn(1), 1);
        assert_eq!((book.points(), book.partial()), (1, 0));
        // The pool cap is a real bound; further excess is discarded.
        book.earn(POINTS_PER_EXCESS * 100);
        assert_eq!(book.points(), POOL_CAP);
        assert_eq!(book.earned(), POOL_CAP);
        assert_eq!(book.earn(POINTS_PER_EXCESS), 0);
        assert_eq!(book.partial(), 0);
        // A job below the cap never reaches this rate: award clamps nothing.
        let mut low =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        let rules = crate::job_content::rules_for(low).unwrap();
        let (applied, excess) = low.award_with_merit(10, rules).unwrap();
        assert_eq!((applied, excess), (10, 0));
    }

    /// The earning gate is level-75 play, not merely "EXP the cap discards": the
    /// default San d'Oria rules cap at 50, so a level-50 victory banks nothing even
    /// though its EXP is discarded, while the earned level-75 cap banks a point.
    #[test]
    fn only_level_75_play_earns_points_not_the_level_50_cap() {
        let mut capped =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        reach(&mut capped, 50);
        let rules = crate::job_content::rules_for(capped).unwrap();
        assert_eq!(rules.level_cap(), 50);
        assert!(!earning(capped, rules));
        let (applied, excess) = capped.award_with_merit(POINTS_PER_EXCESS, rules).unwrap();
        // re788: a career at a limit banks to one short of the next level
        // (7,799 of the 50->51 step); only the rest is excess.
        assert_eq!((applied, excess), (7_799, POINTS_PER_EXCESS - 7_799));
        let mut book = Book::default();
        if excess > 0 && earning(capped, rules) {
            book.earn(excess);
        }
        assert_eq!((book.points(), book.partial()), (0, 0));
        // The earned 75 cap does earn, and the same gate admits it.
        let mut top = maxed(Job::Warrior);
        let top_rules = crate::job_content::rules_for(top).unwrap();
        assert_eq!(top_rules.level_cap(), LEVEL);
        assert!(earning(top, top_rules));
        let (applied, excess) = top.award_with_merit(POINTS_PER_EXCESS, top_rules).unwrap();
        assert_eq!((applied, excess), (0, POINTS_PER_EXCESS));
        let mut book = Book::default();
        if excess > 0 && earning(top, top_rules) {
            book.earn(excess);
        }
        assert_eq!(book.points(), 1);
    }

    #[test]
    fn spend_needs_the_main_job_the_cap_and_the_points() {
        let mut book = Book::default();
        let warrior = maxed(Job::Warrior);
        assert!(book.spend(warrior, Group2::WarriorsCharge).is_err());
        book.earn(POINTS_PER_EXCESS * 3);
        // A row of another main job is refused even with points in hand.
        let thief = maxed(Job::Thief);
        assert!(book.spend(thief, Group2::WarriorsCharge).is_err());
        assert!(book.spend(warrior, Group2::WarriorsCharge).unwrap());
        assert!(book.spend(warrior, Group2::WarriorsCharge).is_err());
        assert_eq!(book.points(), 2);
        assert_eq!(book.spent_for(Job::Warrior), 1);
        // The gate is the earned level cap, not merely a main job.
        let mut low = Book::default();
        low.earn(POINTS_PER_EXCESS);
        let mut below =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        reach(&mut below, 50);
        assert_eq!(crate::melee_skills::career_level(below), 50);
        assert!(low.spend(below, Group2::Savagery).is_err());
        // Respec refunds the current job's allocations and keeps the others.
        book.spend(warrior, Group2::Savagery).unwrap();
        let mut both = book;
        both.spend(thief, Group2::Feint).unwrap();
        assert_eq!(both.spent(), 3);
        assert_eq!(both.respec(warrior).unwrap(), 2);
        assert_eq!(both.spent_for(Job::Warrior), 0);
        assert_eq!(both.spent_for(Job::Thief), 1);
        assert_eq!(both.points(), 2);
        assert!(both.respec(below).is_err());
        // A sink outside the group-2 rows still takes exactly one earned point,
        // and an empty pool refuses instead of going negative.
        assert_eq!(both.spend_point().unwrap(), 1);
        assert_eq!(both.spent(), 1, "no group-2 row was allocated");
        assert_eq!(both.spend_point().unwrap(), 0);
        assert_eq!(both.spend_point().unwrap_err(), "Not enough merit points");
        assert_eq!(both.points(), 0);
    }

    #[test]
    fn every_group_two_row_changes_only_its_own_quantity() {
        let warrior = maxed(Job::Warrior);
        let monk = maxed(Job::Monk);
        let white = maxed(Job::WhiteMage);
        let thief = maxed(Job::Thief);
        let empty = Book::default();
        // WAR
        assert_eq!(weapon_skill_base(warrior, empty, 100), 100);
        let war = allocated_book(Job::Warrior, &Group2::EVERY[..4]);
        assert_eq!(weapon_skill_base(warrior, war, 100), 115);
        assert_eq!(ranged_accuracy(warrior, empty), 0);
        assert_eq!(ranged_accuracy(warrior, war), 15);
        assert_eq!(tomahawk_damage(warrior, empty), 0);
        assert_eq!(
            tomahawk_damage(warrior, war),
            entry(Group2::Tomahawk).effect.value
        );
        let mut charged = war;
        assert!(charged.arm(Group2::WarriorsCharge));
        assert_eq!(weapon_skill_damage(warrior, &mut charged, 100), 130);
        // The arm is spent once; a second weapon skill is unchanged.
        assert_eq!(weapon_skill_damage(warrior, &mut charged, 100), 100);
        // MNK
        let mnk = allocated_book(Job::Monk, &Group2::EVERY[4..8]);
        assert_eq!(counter_damage(monk, empty, 100), 100);
        assert_eq!(counter_damage(monk, mnk, 100), 125);
        assert_eq!(tp_gain(monk, empty, 100, true), 100);
        assert_eq!(tp_gain(monk, mnk, 100, true), 125);
        assert_eq!(tp_gain(monk, mnk, 100, false), 100);
        let mut mantrad = mnk;
        assert!(mantrad.start_window(Group2::Mantra));
        assert_eq!(mantra_heal(monk, mantrad, 100), 125);
        mantrad.tick();
        assert_eq!(
            mantrad.window(Group2::Mantra),
            entry(Group2::Mantra).duration - 1
        );
        assert_eq!(hand_to_hand_accuracy(monk, empty, true), 0);
        assert_eq!(hand_to_hand_accuracy(monk, mnk, true), 0);
        let mut formless = mnk;
        assert!(formless.start_window(Group2::FormlessStrikes));
        assert_eq!(hand_to_hand_accuracy(monk, formless, true), 15);
        assert_eq!(hand_to_hand_accuracy(monk, formless, false), 0);
        // WHM
        let whm = allocated_book(Job::WhiteMage, &Group2::EVERY[8..10]);
        assert_eq!(martyr(white, empty, 1000), None);
        assert_eq!(martyr(white, whm, 1000), Some((100, 200)));
        assert_eq!(devotion(white, empty), None);
        assert_eq!(
            devotion(white, whm),
            Some((
                entry(Group2::Devotion).mp_price,
                entry(Group2::Devotion).effect.value
            ))
        );
        // THF
        // Dia III is a spell-granting Red Mage row, not part of the THF
        // ability/effect batch covered below.
        let thf = allocated_book(Job::Thief, &Group2::EVERY[10..13]);
        let mut striking = thf;
        assert_eq!(feint_ticks(thief, empty), 0);
        assert_eq!(feint_ticks(thief, thf), entry(Group2::Feint).duration);
        assert_eq!(aura_ticks(thief, empty), 0);
        assert_eq!(aura_ticks(thief, thf), entry(Group2::AuraSteal).duration);
        assert!(striking.arm(Group2::AssassinsCharge));
        assert_eq!(strike_damage(thief, &mut striking, 100), 150);
        assert_eq!(strike_damage(thief, &mut striking, 100), 100);
        // Every allocation is worth exactly one point and no row leaks into
        // another job's quantity.
        assert_eq!(war.spent(), 4);
        assert_eq!(mnk.spent(), 4);
        assert_eq!(whm.spent(), 2);
        assert_eq!(thf.spent(), 3);
        assert_eq!(ranged_accuracy(warrior, thf), 0);
        assert_eq!(tomahawk_damage(warrior, mnk), 0);
        assert_eq!(counter_damage(monk, war, 100), 100);
        assert_eq!(tp_gain(monk, whm, 100, true), 100);
    }

    #[test]
    fn record_round_trips_and_rejects_tampering() {
        let warrior = maxed(Job::Warrior);
        let mut book = allocated_book(Job::Warrior, &Group2::EVERY[..4]);
        assert!(book.arm(Group2::WarriorsCharge));
        assert!(!book.arm(Group2::WarriorsCharge));
        assert!(!book.arm(Group2::Savagery));
        assert!(book.start_recast(Group2::Tomahawk));
        assert!(book.start_window(Group2::Mantra));
        assert!(!book.start_window(Group2::Mantra));
        book.validate().unwrap();
        let encoded = book.encode();
        assert_eq!(Book::decode(&encoded).unwrap(), book);
        assert_eq!(Book::decode(&[0; RECORD_SIZE]).unwrap(), Book::default());
        // Out-of-range points, unearned allocations, and timers fail. All
        // sixteen allocation bits name real rows, but a save cannot spend
        // more group-two points than it has ever earned.
        let mut bad = encoded;
        bad[16..20].copy_from_slice(&(POOL_CAP + 1).to_le_bytes());
        assert!(Book::decode(&bad).is_err());
        let mut bad = encoded;
        bad[28..30].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(Book::decode(&bad).is_err());
        let mut bad = encoded;
        bad[50..52].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(Book::decode(&bad).is_err());
        let mut bad = encoded;
        bad[34..36].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(Book::decode(&bad).is_err());
        let mut other = encoded;
        other[8] ^= 0x40;
        assert!(Book::decode(&other).is_err());
        // A window on a row that owns none is rejected too.
        let mut bad = encoded;
        bad[36..38].copy_from_slice(&60u16.to_le_bytes());
        assert!(Book::decode(&bad).is_err());
        assert_eq!(book.respec(warrior).unwrap(), 4);
    }

    #[test]
    fn summary_lists_every_row_with_spent_and_available() {
        let warrior = maxed(Job::Warrior);
        let mut book = Book::default();
        book.earn(POINTS_PER_EXCESS * 5);
        book.spend(warrior, Group2::Savagery).unwrap();
        let summary = summary(warrior, book);
        assert_eq!(
            (summary.earned, summary.spent, summary.available),
            (5, 1, 4)
        );
        assert_eq!(summary.rows.len(), Group2::EVERY.len());
        let savagery = summary
            .rows
            .iter()
            .find(|r| r.row == Group2::Savagery)
            .unwrap();
        assert!(savagery.allocated && savagery.active);
        assert_eq!(savagery.reason, Some("Already allocated"));
        let mantra = summary
            .rows
            .iter()
            .find(|r| r.row == Group2::Mantra)
            .unwrap();
        assert!(!mantra.allocated && !mantra.active);
        assert_eq!(mantra.reason, Some("Merits apply to the main job only"));
        let tomahawk = summary
            .rows
            .iter()
            .find(|r| r.row == Group2::Tomahawk)
            .unwrap();
        assert_eq!(tomahawk.reason, None);
        // An exhausted pool names the points, never a hidden grant.
        let mut poor = Book::default();
        assert_eq!(
            poor.spend(warrior, Group2::Tomahawk).unwrap_err(),
            "Not enough merit points"
        );
        assert_eq!(poor.points(), 0);
    }

    #[test]
    fn general_strength_merit_spends_atomically_caps_and_respecs() {
        let mut pool = Book::default();
        pool.earn(POINTS_PER_EXCESS * 10);
        let mut general = GeneralBook::default();
        for _ in 0..GENERAL_ATTRIBUTE_CAP {
            assert!(general.spend_strength(&mut pool).unwrap());
        }
        assert_eq!(
            (general.strength(), general.strength_bonus(), pool.points()),
            (8, 8, 2)
        );
        let full = (pool, general);
        assert!(general.spend_strength(&mut pool).is_err());
        assert_eq!((pool, general), full, "category cap refusal is atomic");
        let encoded = general.encode();
        assert_eq!(GeneralBook::decode(&encoded).unwrap(), general);
        let mut corrupt = encoded;
        corrupt[8] = GENERAL_ATTRIBUTE_CAP + 1;
        assert!(GeneralBook::decode(&corrupt).is_err());
        assert_eq!(general.respec(&mut pool).unwrap(), 8);
        assert_eq!((general, pool.points()), (GeneralBook::default(), 10));
        let empty = (pool, general);
        let mut empty_pool = Book::default();
        assert!(general.spend_strength(&mut empty_pool).is_err());
        assert_eq!((pool, general), empty, "empty-pool refusal is atomic");
    }

    #[test]
    fn general_vitality_merit_uses_shared_pool_and_keeps_gmh1_stable() {
        let mut pool = Book::default();
        pool.earn(POINTS_PER_EXCESS * 10);
        let mut general = GeneralBook::default();
        assert!(general.spend_strength(&mut pool).unwrap());
        let gmh1 = general.encode();
        assert!(general.spend_vitality(&mut pool).unwrap());
        assert_eq!(
            (general.strength(), general.vitality(), general.spent()),
            (1, 1, 2)
        );
        assert_eq!(general.vitality_bonus(), 1);
        assert_eq!(pool.points(), 8);
        assert_eq!(GeneralBook::decode(&gmh1).unwrap().strength(), 1);
        let decoded = GeneralBook::decode(&gmh1)
            .unwrap()
            .with_vitality_record(&general.encode_vitality())
            .unwrap();
        assert_eq!(decoded, general);
        let before = (pool, general);
        general.vitality = GENERAL_VITALITY_CAP;
        let full = general;
        assert!(general.spend_vitality(&mut pool).is_err());
        assert_eq!(general, full);
        general = before.1;
        assert_eq!(general.respec(&mut pool).unwrap(), 2);
        assert_eq!(pool.points(), 10);
        let mut no_points = Book::default();
        assert!(general.spend_vitality(&mut no_points).is_err());
        assert_eq!(general, GeneralBook::default());
    }

    #[test]
    fn general_dexterity_merit_uses_shared_pool_and_keeps_prior_records_stable() {
        let mut pool = Book::default();
        pool.earn(POINTS_PER_EXCESS * 10);
        let mut general = GeneralBook::default();
        assert!(general.spend_strength(&mut pool).unwrap());
        assert!(general.spend_vitality(&mut pool).unwrap());
        let prior_records = (general.encode(), general.encode_vitality());
        for _ in 0..GENERAL_DEXTERITY_CAP {
            assert!(general.spend_dexterity(&mut pool).unwrap());
        }
        assert_eq!(
            (
                general.dexterity(),
                general.dexterity_bonus(),
                general.spent()
            ),
            (8, 8, 10)
        );
        assert_eq!(pool.points(), 0);
        assert_eq!(general.encode(), prior_records.0);
        assert_eq!(general.encode_vitality(), prior_records.1);
        let decoded = GeneralBook::decode(&general.encode())
            .unwrap()
            .with_vitality_record(&general.encode_vitality())
            .unwrap()
            .with_dexterity_record(&general.encode_dexterity())
            .unwrap();
        assert_eq!(decoded, general);
        let full = (pool, general);
        assert!(general.spend_dexterity(&mut pool).is_err());
        assert_eq!((pool, general), full, "category cap refusal is atomic");
        assert_eq!(general.respec(&mut pool).unwrap(), 10);
        assert_eq!((general, pool.points()), (GeneralBook::default(), 10));
    }

    #[test]
    fn remaining_general_attributes_share_pool_respec_and_gma1_codec() {
        let mut pool = Book::default();
        pool.earn(POINTS_PER_EXCESS * 32);
        let mut general = GeneralBook::default();
        for _ in 0..GENERAL_ATTRIBUTE_EXTENSION_CAP - 1 {
            general.spend_agility(&mut pool).unwrap();
            general.spend_intelligence(&mut pool).unwrap();
            general.spend_mind(&mut pool).unwrap();
            general.spend_charisma(&mut pool).unwrap();
        }
        general.spend_agility(&mut pool).unwrap();
        general.spend_intelligence(&mut pool).unwrap();
        assert_eq!(pool.points(), 0);
        assert_eq!(general.spent(), 30);
        assert_eq!(
            (
                general.agility_bonus(),
                general.intelligence_bonus(),
                general.mind_bonus(),
                general.charisma_bonus()
            ),
            (8, 8, 7, 7)
        );
        let decoded = GeneralBook::decode(&general.encode())
            .unwrap()
            .with_vitality_record(&general.encode_vitality())
            .unwrap()
            .with_dexterity_record(&general.encode_dexterity())
            .unwrap()
            .with_attribute_extension_record(&general.encode_attribute_extension())
            .unwrap();
        assert_eq!(decoded, general);
        let mut corrupt = general.encode_attribute_extension();
        corrupt[11] = GENERAL_ATTRIBUTE_EXTENSION_CAP + 1;
        assert!(GeneralBook::default()
            .with_attribute_extension_record(&corrupt)
            .is_err());
        assert_eq!(general.respec(&mut pool).unwrap(), 30);
        assert_eq!((general, pool.points()), (GeneralBook::default(), 30));
    }
}
