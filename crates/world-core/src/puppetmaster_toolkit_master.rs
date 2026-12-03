//! PTK-only master traits and native hand-to-hand rows. The earlier WSK/PFD
//! dictionaries remain frozen; coefficients below are selected offline rules.
use crate::post75_traits::{self, id};
use crate::{
    attributes::Attribute,
    inventory::Bag,
    jobs::{Career, Job},
    melee_skills::{self, Skill},
    physical,
    puppetmaster_feedback::Properties,
    skillchains::Chain,
    weapon_skills::{self, Definition, Id, TpAxis},
};

pub const SECONDARY_TARGET_TP: u16 = 60;
pub const SOURCE: &str = "PTK_MASTER1 earlier-than-June2010\ntraits MartialArts25:80,50:100,75:120 Evasion20:10,40:22,60:35 ResistSlow10:10,50:20,70:30 strongest-family solo-no-support\nmaster-native2,3,4,6,7,8,12 reuseCombo42040 Raging5 Stringing-always-locked no-generic-awakening-alias\npolicy authored-WSC-FTP-critical-defense-bypass-and-effect-magnitudes native-names-qualitative-families historical-numerical-proof-qualified\npet-WS Slapstick3 Knockout1 Mortar1 Chimera1 Clipper2 Cannibal1 Arcuballista1 Daze1 Piercer1 Bone3\npet-effects Knockout-EVA50-1800 Mortar-missingHP-half Cannibal-skill150percent-PDT-no-EVA-DEF Piercer-DEF50percent Daze-Bone-Stun120 no-later-Shatterer-Shredder\n";
pub const MARTIAL_ARTS_TIERS: [(u8, u16); 3] = [(25, 80), (50, 100), (75, 120)];
pub const EVASION_TIERS: [(u8, u16); 3] = [(20, 10), (40, 22), (60, 35)];
pub const RESIST_SLOW_TIERS: [(u8, u16); 3] = [(10, 10), (50, 20), (70, 30)];
pub const PET_WS_HITS: [(u16, u8); 10] = [
    (402, 3),
    (403, 1),
    (404, 1),
    (405, 1),
    (406, 2),
    (407, 1),
    (408, 1),
    (409, 1),
    (410, 1),
    (468, 3),
];
pub const KNOCKOUT_POWER: u16 = 50;
pub const KNOCKOUT_DURATION: u16 = 1800;
pub const STUN_DURATION: u16 = 120;
pub const PIERCE_DEFENSE: [u16; 3] = [50, 75, 100];
pub const CRITICAL_TP: [u16; 3] = [10, 30, 50];
pub const MORTAR_DIVISOR: u16 = 2;
pub const CANNIBAL_SKILL_PERCENT: u16 = 150;
pub const TP_POWER_DIVISOR: u16 = 20;
pub const AREA_RADIUS: f32 = 3.5;
pub const DIA_DEFENSE_DOWN: [u16; 2] = [10, 15];
pub const BIO_ATTACK_DOWN: [u16; 2] = [5, 10];

pub const NATIVE_IDS: [Id; 7] = [
    Id::PupShoulderTackle,
    Id::PupOneInchPunch,
    Id::PupBackhandBlow,
    Id::PupSpinningAttack,
    Id::PupHowlingFist,
    Id::PupDragonKick,
    Id::PupStringingPummel,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MasterEffect {
    Stun,
    Area,
}

#[derive(Clone, Copy, Debug)]
pub struct NativeRow {
    pub id: Id,
    pub name: &'static str,
    pub skill: u16,
    pub properties: Properties,
    pub effect: Option<MasterEffect>,
}
const fn pair(a: Chain, b: Chain) -> Properties {
    Properties([Some(a), Some(b), None])
}
pub const NATIVE_ROWS: [NativeRow; 7] = [
    NativeRow {
        id: Id::PupShoulderTackle,
        name: "Shoulder Tackle",
        skill: 40,
        properties: pair(Chain::Impaction, Chain::Reverberation),
        effect: Some(MasterEffect::Stun),
    },
    NativeRow {
        id: Id::PupOneInchPunch,
        name: "One Inch Punch",
        skill: 75,
        properties: Properties::one(Chain::Compression),
        effect: None,
    },
    NativeRow {
        id: Id::PupBackhandBlow,
        name: "Backhand Blow",
        skill: 100,
        properties: Properties::one(Chain::Detonation),
        effect: None,
    },
    NativeRow {
        id: Id::PupSpinningAttack,
        name: "Spinning Attack",
        skill: 150,
        properties: pair(Chain::Liquefaction, Chain::Impaction),
        effect: Some(MasterEffect::Area),
    },
    NativeRow {
        id: Id::PupHowlingFist,
        name: "Howling Fist",
        skill: 200,
        properties: pair(Chain::Transfixion, Chain::Impaction),
        effect: None,
    },
    NativeRow {
        id: Id::PupDragonKick,
        name: "Dragon Kick",
        skill: 225,
        properties: Properties::one(Chain::Fragmentation),
        effect: None,
    },
    NativeRow {
        id: Id::PupStringingPummel,
        name: "Stringing Pummel",
        skill: 0,
        properties: pair(Chain::Gravitation, Chain::Liquefaction),
        effect: None,
    },
];

const fn definition_row(hits: u8, wsc: [u16; 7], ftp: [u16; 3]) -> Definition {
    Definition {
        hits,
        tp_axis: TpAxis::Damage,
        effect: None,
        wsc,
        ftp,
        accuracy: [0; 3],
    }
}
const DEFINITIONS: [Definition; 7] = [
    definition_row(1, [100, 0, 100, 0, 0, 0, 0], [1000; 3]),
    definition_row(1, [200, 0, 200, 0, 0, 0, 0], [1000; 3]),
    definition_row(1, [0, 600, 0, 0, 0, 0, 0], [1000; 3]),
    definition_row(2, [300, 0, 0, 0, 0, 0, 0], [1000, 1500, 2000]),
    definition_row(2, [300, 0, 300, 0, 0, 0, 0], [1500, 2000, 2500]),
    definition_row(2, [0, 0, 0, 500, 0, 0, 0], [2000, 2500, 3000]),
    definition_row(6, [300, 0, 300, 0, 0, 0, 0], [1000; 3]),
];

pub fn from_id(id: u16) -> Option<Id> {
    NATIVE_IDS.into_iter().find(|row| row.id() == id)
}
pub fn native_row(id: Id) -> Option<&'static NativeRow> {
    NATIVE_ROWS.iter().find(|row| row.id == id)
}
pub fn definition(id: Id) -> &'static Definition {
    &DEFINITIONS[NATIVE_IDS
        .iter()
        .position(|row| *row == id)
        .expect("PTK native WS")]
}
pub fn name(id: Id) -> &'static str {
    native_row(id).expect("PTK native WS").name
}
pub fn family(_: Id) -> Skill {
    Skill::HandToHand
}
pub fn threshold(id: Id) -> u16 {
    native_row(id).expect("PTK native WS").skill
}

/// The caller still enforces ownership, action state, target and actual payment.
/// This wrapper alone changes no old WSK dictionary or identity-bound permission.
pub fn ws_eligibility(
    adopted: bool,
    id: Id,
    c: Career,
    bag: Bag,
    skills: melee_skills::State,
    stringing_unlocked: bool,
    mythic: bool,
) -> Option<&'static str> {
    let native = native_row(id);
    let pup_permission = matches!(id, Id::RagingFists | Id::LegacyCombo);
    if !adopted || native.is_none() && !pup_permission {
        return if native.is_some() {
            Some("Adopt the Puppetmaster toolkit first")
        } else {
            weapon_skills::eligibility_with(id, c, bag, skills, mythic)
        };
    }
    if id == Id::PupStringingPummel {
        if !stringing_unlocked {
            return Some("Earn the independent Stringing Pummel quest first");
        }
        if c.main() != Some(Job::Puppetmaster) || melee_skills::career_level(c) < 75 {
            return Some("Stringing Pummel requires main Puppetmaster75");
        }
    }
    if pup_level(c) == 0 {
        return if native.is_some() {
            Some("Puppetmaster main or support required")
        } else {
            weapon_skills::eligibility_with(id, c, bag, skills, mythic)
        };
    }
    let Ok(rules) = crate::job_content::rules_for(c) else {
        return Some("Invalid career rules");
    };
    if c.validate(rules).is_err() || c.main().is_none() {
        return Some("Earned campaign job required");
    }
    if !skills.enabled() || !skills.extension_enabled() {
        return Some("Adopt the melee skill extensions first");
    }
    if melee_skills::weapon(bag) != Skill::HandToHand {
        return Some("Equip the matching weapon family");
    }
    if !bag.loadout.enabled() || bag.loadout.validate(bag, c).is_err() {
        return Some("Legal owned equipment required");
    }
    if melee_skills::active_cap(c, Skill::HandToHand) == 0 {
        return Some("Job does not permit this weapon skill");
    }
    let required = native.map_or(if id == Id::RagingFists { 125 } else { 5 }, |r| r.skill);
    (skills.effective(c, Skill::HandToHand) < required).then_some("Earn the required combat skill")
}

pub fn pup_level(c: Career) -> u8 {
    if c.main() == Some(Job::Puppetmaster) {
        return melee_skills::career_level(c);
    }
    if c.solo_trial() {
        return 0;
    }
    crate::puppetmaster::effective_level(c)
}
fn tier(level: u8, values: &[(u8, u16)]) -> u16 {
    values
        .iter()
        .rev()
        .find(|(required, _)| level >= *required)
        .map_or(0, |(_, value)| *value)
}
pub fn martial_arts_reduction(adopted: bool, c: Career) -> u16 {
    let legacy = crate::campaign_timing::martial_arts_delay_reduction(c);
    if !adopted {
        return legacy;
    }
    legacy.max(tier(pup_level(c), &MARTIAL_ARTS_TIERS))
}
pub fn evasion_bonus(adopted: bool, c: Career, legacy_trait: u16) -> u16 {
    if !adopted {
        return legacy_trait;
    }
    // LandSandBoat's own values to 75; above 75 its tier's (48 at 76).
    let level = pup_level(c);
    let native = tier(level, &EVASION_TIERS);
    legacy_trait.max(post75_traits::retail_or(
        id::EVASION_BONUS,
        Job::Puppetmaster,
        level,
        native,
    ))
}
pub fn resist_slow(adopted: bool, c: Career, legacy_trait: u8) -> u8 {
    if !adopted {
        return legacy_trait;
    }
    // The authored 30% continued above 75 by the retail rise.
    let level = pup_level(c);
    let native = tier(level, &RESIST_SLOW_TIERS) as u8;
    legacy_trait.max(post75_traits::scaled_percent(
        id::RESIST_SLOW,
        Job::Puppetmaster,
        level,
        native,
    ))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MasterTiming {
    /// Complete pair interval before equipment/spell haste.
    pub cycle: u16,
    /// Each hand's TP divisor, before haste.
    pub tp_delay: u16,
    pub hands: u16,
}
pub fn melee_timing(adopted: bool, c: Career, bag: Bag) -> Option<MasterTiming> {
    if !adopted
        || pup_level(c) == 0
        || !c.weapon_timing_enabled()
        || melee_skills::weapon(bag) != Skill::HandToHand
    {
        return None;
    }
    let addition = match bag.weapon {
        Some(item) => crate::midgame::hand_bonus(item)?.client_delay,
        None => 0,
    };
    let cycle = (480u16 + addition).saturating_sub(martial_arts_reduction(true, c));
    Some(MasterTiming {
        cycle,
        tp_delay: cycle / 2,
        hands: 2,
    })
}
pub fn tp_scale(values: [u16; 3], tp: u16) -> u16 {
    let n = u32::from(tp.clamp(1000, 3000) - 1000);
    let i = (n / 1000).min(1) as usize;
    (u32::from(values[i])
        + (u32::from(values[i + 1]) - u32::from(values[i])) * (n - i as u32 * 1000) / 1000)
        as u16
}
pub fn resolve_hit(
    id: Id,
    hit: u8,
    tp: u16,
    a: physical::Fighter,
    mut d: physical::Fighter,
    profile: physical::DefenseProfile,
    rng: &mut melee_skills::State,
) -> weapon_skills::Outcome {
    let zero = weapon_skills::Outcome {
        landed: false,
        defense: physical::DefenseOutcome {
            damage: 0,
            defense: None,
            shield_blocked: 0,
        },
    };
    if hit >= definition(id).hits || !(1000..=3000).contains(&tp) || d.immune {
        return zero;
    }
    if !rng.roll(weapon_skills::hit_chance(id, tp, a, d)) {
        return zero;
    }
    if id == Id::PupOneInchPunch {
        d.defense =
            ((u32::from(d.defense) * u32::from(100 - tp_scale(PIERCE_DEFENSE, tp))) / 100) as u16;
    }
    let critical = a.critical
        || matches!(id, Id::PupBackhandBlow | Id::PupStringingPummel)
            && rng.roll(
                (u16::from(physical::critical_chance(
                    a.stats.get(Attribute::Dexterity),
                    d.stats.get(Attribute::Agility),
                )) + tp_scale(CRITICAL_TP, tp))
                .min(95) as u8,
            );
    let defense = physical::resolve_weapon_skill(
        a,
        d,
        profile,
        weapon_skills::base_damage(id, hit, tp, a, d),
        critical,
        rng,
    );
    weapon_skills::Outcome {
        landed: defense.defense != Some(Skill::Parry),
        defense,
    }
}

pub fn validate_definition() -> Result<(), String> {
    if NATIVE_ROWS.len() != NATIVE_IDS.len()
        || NATIVE_ROWS.iter().enumerate().any(|(i, row)| {
            row.id != NATIVE_IDS[i] || row.name.is_empty() || DEFINITIONS[i].hits == 0
        })
    {
        return Err("Invalid native Puppetmaster master WS table".into());
    }
    Ok(())
}
pub fn identity() -> u64 {
    let mut bytes = SOURCE.as_bytes().to_vec();
    bytes.extend(SECONDARY_TARGET_TP.to_le_bytes());
    for tiers in [MARTIAL_ARTS_TIERS, EVASION_TIERS, RESIST_SLOW_TIERS] {
        for (level, value) in tiers {
            bytes.push(level);
            bytes.extend(value.to_le_bytes());
        }
    }
    for (i, row) in NATIVE_ROWS.iter().enumerate() {
        bytes.extend(row.id.id().to_le_bytes());
        bytes.extend((row.name.len() as u16).to_le_bytes());
        bytes.extend(row.name.as_bytes());
        bytes.extend(row.skill.to_le_bytes());
        bytes.extend(row.properties.0.map(|v| v.map_or(255, |v| v as u8)));
        bytes.push(row.effect.map_or(255, |v| v as u8));
        let d = DEFINITIONS[i];
        bytes.push(d.hits);
        bytes.push(d.tp_axis as u8);
        bytes.push(d.effect.map_or(255, |v| v as u8));
        for value in d.wsc {
            bytes.extend(value.to_le_bytes());
        }
        for value in d.ftp {
            bytes.extend(value.to_le_bytes());
        }
        for value in d.accuracy {
            bytes.extend(value.to_le_bytes());
        }
    }
    for (action, hits) in PET_WS_HITS {
        bytes.extend(action.to_le_bytes());
        bytes.push(hits);
    }
    for value in [
        KNOCKOUT_POWER,
        KNOCKOUT_DURATION,
        STUN_DURATION,
        MORTAR_DIVISOR,
        CANNIBAL_SKILL_PERCENT,
        TP_POWER_DIVISOR,
    ]
    .into_iter()
    .chain(PIERCE_DEFENSE)
    .chain(CRITICAL_TP)
    .chain(DIA_DEFENSE_DOWN)
    .chain(BIO_ATTACK_DOWN)
    {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend(AREA_RADIUS.to_bits().to_le_bytes());
    crate::area::fingerprint(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Levels 76-99: Evasion Bonus 35 -> the table's 48 at 76, Resist Slow 30%
    /// x25/20 at 81 (75 holds).
    #[test]
    fn trait_tiers_continue_above_seventy_five() {
        let pup = |l| post75_traits::career_at(Job::Puppetmaster, l);
        let eva = |l| evasion_bonus(true, pup(l), 0);
        assert_eq!([eva(75), eva(76)], [35, 48]);
        let slow = |l| resist_slow(true, pup(l), 0);
        assert_eq!([slow(75), slow(80), slow(81)], [30, 30, 37]);
        assert_eq!(evasion_bonus(false, pup(99), 0), 0);
    }
}
