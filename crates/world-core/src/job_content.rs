//! Explicit prototype career data, independently authored for integration work.
//! These EXP thresholds and anonymous starter-spell eligibility are not retail
//! tables. Learning and Mend/Ember casting are connected to host-owned job UI.
use crate::jobs::{Rules, SpellId, SpellRule, ROSTER_EXTRA};
use std::sync::OnceLock;
pub const STARTER_HEALING: u16 = 100;
pub const STARTER_ELEMENTAL: u16 = 101;
pub const BENEDICTION_RECAST: u32 = 60 * 60 * 60;
pub const MANAFONT_RECAST: u32 = 60 * 60 * 60;
pub const MANAFONT_DURATION: u16 = 60 * 60;
/// Own integration policy: timed free learned casting, not a retail spell table.
pub fn manafont_identity() -> u64 {
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| {
        let mut bytes = b"own-career-manafont-v1".to_vec();
        bytes.extend(crate::resources::identity().to_le_bytes());
        bytes.extend(MANAFONT_RECAST.to_le_bytes());
        bytes.extend(MANAFONT_DURATION.to_le_bytes());
        bytes.extend([crate::jobs::Job::BlackMage as u8, 1, 0]);
        bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
    })
}
/// Own deterministic damage-interruption policy; retail skill/chance formulas remain open.
pub fn interruption_identity() -> u64 {
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| {
        let mut bytes = b"own-career-damage-interruption-v1".to_vec();
        bytes.extend(manafont_identity().to_le_bytes());
        // Incoming HP loss wins completion ties. Active Manafont protects only living casts.
        bytes.extend([1, 1, 1]);
        bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
    })
}
/// Own prototype consumable mapping; no retail item or spell identities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum StarterScroll {
    Healing = 1,
    Elemental = 2,
}
impl StarterScroll {
    pub const ALL: [Self; 2] = [Self::Healing, Self::Elemental];
    pub fn decode(key: u8) -> Result<Self, String> {
        match key {
            1 => Ok(Self::Healing),
            2 => Ok(Self::Elemental),
            _ => Err("Unknown starter scroll.".into()),
        }
    }
    pub fn item(self) -> crate::inventory::Item {
        match self {
            Self::Healing => crate::inventory::Item::HealingPrimer,
            Self::Elemental => crate::inventory::Item::ElementalPrimer,
        }
    }
    pub fn spell(self) -> SpellId {
        SpellId::new(match self {
            Self::Healing => STARTER_HEALING,
            Self::Elemental => STARTER_ELEMENTAL,
        })
        .expect("bounded authored spell keys")
    }
}
/// Explicit own melee profiles, in Job::ALL order. A blade is an authored
/// training item, not a retail weapon family or equip table.
const MELEE: [(u16, Option<u16>); 6] = [
    (24, Some(30)), // Warrior
    (28, None),     // Monk
    (20, None),     // White Mage
    (20, None),     // Black Mage
    (22, Some(26)), // Red Mage
    (24, Some(28)), // Thief
];
pub fn combat_identity() -> u64 {
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| {
        let mut bytes = b"own-job-melee-v1".to_vec();
        for (unarmed, blade) in MELEE {
            bytes.extend(unarmed.to_le_bytes());
            bytes.extend(blade.unwrap_or(0).to_le_bytes());
        }
        // One damage per level above1, maximum39; bind these rules too.
        bytes.extend([1, 39]);
        bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
    })
}
/// Bind the same melee table plus the exclusion of Medic/Guard training actions.
/// Keep the older melee identity readable for explicit, safe adoption.
pub fn career_identity() -> u64 {
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| {
        let mut bytes = b"own-job-career-v2".to_vec();
        bytes.extend(combat_identity().to_le_bytes());
        bytes.push(0); // Training actions disabled.
        bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
    })
}
pub fn ability_identity() -> u64 {
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| {
        let mut bytes = b"own-career-benediction-v1".to_vec();
        bytes.extend(career_identity().to_le_bytes());
        bytes.extend(BENEDICTION_RECAST.to_le_bytes());
        bytes.extend([crate::jobs::Job::WhiteMage as u8, 1, 0]); // main job, level, MP
        bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
    })
}
pub fn blade_allowed(career: crate::jobs::Career) -> bool {
    !career.has_combat_rules()
        || career.main().is_some_and(|job| match job.frozen() {
            Some(slot) => MELEE[slot].1.is_some(),
            None => crate::roster_jobs::melee(job).is_some_and(|(_, blade)| blade.is_some()),
        })
}
pub fn strike_damage(
    career: crate::jobs::Career,
    bag: crate::inventory::Bag,
    progress: crate::progression::Progress,
    role: crate::roles::Role,
) -> Result<u16, String> {
    if bag.expanded() && career.campaign().is_none() {
        return Err("Expanded inventory requires a campaign character.".into());
    }
    bag.loadout.validate(bag, career)?;
    let rules = rules_for(career)?;
    career.validate(rules)?;
    if bag.requires_hand_to_hand_format()
        && !career.hand_to_hand_enabled()
        && !crate::campaign_timing::enabled(career)
    {
        return Err("Hand-to-hand inventory requires hand-to-hand career rules.".into());
    }
    if bag.requires_upgrade_format() && !career.upgrades_enabled() {
        return Err("Upgrade weapon inventory requires upgrade career rules.".into());
    }
    if bag.requires_equipment_format() && !career.equipment_enabled() {
        return Err("Starter weapon inventory requires equipment career rules.".into());
    }
    if bag
        .weapon
        .is_some_and(|item| !crate::equipment::allowed(career, item))
    {
        return Err("Current job cannot equip this weapon.".into());
    }
    if !career.has_combat_rules() {
        return Ok(bag.strike_damage() + progress.damage_bonus() + role.damage_bonus());
    }
    let job = career
        .main()
        .ok_or("Job combat requires an active career.")?;
    // Roster-only jobs have no authored MELEE row yet. Refuse rather than index
    // past the six-row table; the availability gate keeps such a career out of
    // play, and a crafted save must fail recoverably rather than panic.
    let (unarmed, blade) = match job.frozen() {
        Some(slot) => MELEE[slot],
        None => crate::roster_jobs::melee(job)
            .ok_or("Job has no authored combat row yet; adopt its job pack first")?,
    };
    let base = if bag.weapon.is_some() {
        if let Some(weapon) = bag.weapon.and_then(crate::equipment::definition) {
            // Own bounded integration balance, not a retail hit formula.
            unarmed.saturating_add(weapon.damage)
        } else {
            blade.ok_or("Current job cannot equip the training blade.")?
        }
    } else {
        unarmed
    };
    let level = career.progress(job, rules)?.level;
    // Preserve old rules' prototype ceiling; the extended campaign permits
    // level/equipment differences to continue affecting actual hits.
    let ceiling = if rules.level_cap() > 20 { 999 } else { 39 };
    Ok(base.saturating_add(u16::from(level - 1)).min(ceiling))
}

/// Prototype encounter rewards, not retail EXP computation.
pub fn victory_xp(opponent: crate::practice::Opponent) -> u32 {
    match opponent {
        crate::practice::Opponent::Scout => 50,
        crate::practice::Opponent::Rival => 100,
        crate::practice::Opponent::Area(_) => crate::area_combat::XP,
    }
}
pub fn prototype() -> Result<&'static Rules, String> {
    static RULES: OnceLock<Result<Rules, String>> = OnceLock::new();
    RULES
        .get_or_init(|| {
            Rules::new(
                vec![0, 100, 250, 500, 900, 1400, 2000, 2700, 3500, 4400],
                vec![
                    SpellRule {
                        id: SpellId::new(STARTER_HEALING)?,
                        levels: [0, 0, 1, 0, 3, 0],
                        roster_levels: [0; ROSTER_EXTRA],
                    },
                    SpellRule {
                        id: SpellId::new(STARTER_ELEMENTAL)?,
                        levels: [0, 0, 0, 1, 2, 0],
                        roster_levels: [0; ROSTER_EXTRA],
                    },
                ],
            )
        })
        .as_ref()
        .map_err(Clone::clone)
}
/// Real starter careers retain the authored EXP progression, with only real
/// spell definitions. Prototype knowledge lives in a separate archive namespace.
pub fn real_spell_rules() -> Result<&'static Rules, String> {
    static RULES: OnceLock<Result<Rules, String>> = OnceLock::new();
    RULES
        .get_or_init(|| crate::spellbook::career_rules(prototype()?.thresholds().to_vec()))
        .as_ref()
        .map_err(Clone::clone)
}
pub fn rules_for(career: crate::jobs::Career) -> Result<&'static Rules, String> {
    if let Some(campaign) = career.campaign() {
        crate::campaign::rules_for_identity(campaign, career.rules_identity())
    } else if career.real_spells_enabled() {
        real_spell_rules()
    } else {
        prototype()
    }
}

/// Select only known rules from the saved header before decoding the career.
/// Unknown campaign IDs/revisions fail instead of falling back to prototype EXP.
pub fn rules_for_record(bytes: &[u8]) -> Result<&'static Rules, String> {
    if ![crate::jobs::RECORD_SIZE, crate::jobs::MAX_RECORD_SIZE].contains(&bytes.len()) {
        return Err("Invalid saved career extent.".into());
    }
    let schema = u32::from_le_bytes(bytes[..4].try_into().unwrap());
    match schema {
        16..=19 if bytes.len() == crate::jobs::MAX_RECORD_SIZE => {
            let campaign = crate::campaign::Campaign::decode(bytes[183])?;
            let identity = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
            crate::campaign::rules_for_identity(campaign, identity)
        }
        8..=15 => real_spell_rules(),
        0..=7 => prototype(),
        _ => Err("Unknown career schema; keep the original save.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_job_melee_profiles_level_caps_and_weapon_permissions_are_independent() {
        use crate::{
            inventory::{Bag, Item},
            jobs::{Career, Job},
            progression::Progress,
            roles::Role,
        };
        let rules = prototype().unwrap();
        let base = [24, 28, 20, 20, 22, 24];
        for (i, job) in Job::ALL.into_iter().enumerate() {
            let mut career = Career::start(job, rules);
            let bag = Bag::default();
            let training = Progress { wins: 100 };
            assert_eq!(
                strike_damage(career, bag, training, Role::Guard).unwrap(),
                base[i]
            );
            career.award(u32::MAX, rules).unwrap();
            assert_eq!(
                strike_damage(career, bag, Progress::default(), Role::Medic).unwrap(),
                (base[i] + 9).min(39)
            );
            let mut blade = Bag::legacy(crate::journey::Journey::Complete);
            assert!(blade.exchange());
            assert!(blade.toggle_weapon());
            assert_eq!(
                strike_damage(career, blade, training, Role::Guard).is_ok(),
                blade_allowed(career)
            );
            assert_eq!(blade.count(Item::TrainingBlade), 1);
        }
    }
    #[test]
    fn prototype_data_is_valid_stable_and_separate_from_training_spell_ids() {
        let rules = prototype().unwrap();
        assert_eq!(rules.level_cap(), 10);
        assert_eq!(rules.identity(), prototype().unwrap().identity());
        assert_ne!(STARTER_HEALING, crate::magic::Spell::Restore as u16);
        assert_ne!(STARTER_ELEMENTAL, crate::magic::Spell::Spark as u16);
    }
}
