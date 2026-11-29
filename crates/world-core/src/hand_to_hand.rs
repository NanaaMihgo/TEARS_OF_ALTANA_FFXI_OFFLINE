//! Versioned hand-to-hand integration. Owned Cesti additions are calibrated;
//! base damage, pair cadence/impact timing and TP remain authored gameplay.
//! Stored offsets3/240 are never used as combat bases. Martial Arts is open.
use crate::{
    equipment::Weapon,
    inventory::{Bag, Item},
    jobs::{Career, ChangeContext, Job},
};

pub const BASE_PAIR_TICKS: u16 = 480;
pub(crate) fn pair_cycle(cycle: u16) -> bool {
    legacy_pair_cycle(cycle) || crate::weapon_timing::puppetmaster_pair_cycle(cycle)
}
/// The exact historical structural set, retained for contextual admission.
/// New PTK pair intervals still require the enclosing adopted-policy validator.
pub(crate) fn legacy_pair_cycle(cycle: u16) -> bool {
    plain_pair_cycle(cycle) || footwork_cycle(cycle)
}
/// An ordinary hand-to-hand pair interval, before any Footwork stance.
fn plain_pair_cycle(cycle: u16) -> bool {
    [BASE_PAIR_TICKS, BASE_PAIR_TICKS + CESTI.client_delay].contains(&cycle)
        || crate::campaign_timing::valid_cycle(cycle)
        || crate::weapon_timing::special_cycle(cycle)
}
/// The same pair interval slowed by Footwork's authored delay. The round keeps
/// this cycle while the stance holds, so it must stay a registered interval.
pub(crate) fn footwork_cycle(cycle: u16) -> bool {
    cycle
        .checked_sub(crate::mnk_toolkit::FOOTWORK_DELAY_TICKS)
        .is_some_and(plain_pair_cycle)
}
pub const CESTI: Weapon = Weapon {
    item: Item::Cesti,
    level: 1,
    jobs: 0x00080be6,
    // These are the owned description's additions, not raw4/288 or absolute stats.
    damage: 1,
    client_delay: 48,
};
pub fn identity(upgrades: bool) -> u64 {
    static IDS: std::sync::OnceLock<[u64; 2]> = std::sync::OnceLock::new();
    IDS.get_or_init(|| [false, true].map(|upgrades| {
        let mut bytes = b"own-hand-to-hand-v1:cesti-bonuses:job-base-per-hand:pair480+bonus:impact15,21:pose30:tp-per-positive-hand:ws60:retain-recovery:monk-kit-once".to_vec();
        bytes.extend(crate::weapon_timing::identity(upgrades).to_le_bytes());
        bytes.extend((CESTI.item as u32).to_le_bytes());
        bytes.push(CESTI.level);
        bytes.extend(CESTI.jobs.to_le_bytes());
        bytes.extend(CESTI.damage.to_le_bytes());
        bytes.extend(CESTI.client_delay.to_le_bytes());
        bytes.extend(BASE_PAIR_TICKS.to_le_bytes());
        bytes.iter().fold(0xcbf29ce484222325, |h,b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3))
    }))[usize::from(upgrades)]
}
pub fn hands(career: Career, bag: Bag) -> u16 {
    if crate::campaign_timing::enabled(career) {
        return crate::campaign_timing::hands(career, bag);
    }
    if career.hand_to_hand_enabled()
        && (bag.weapon == Some(Item::Cesti)
            || (bag.weapon.is_none() && career.main() == Some(Job::Monk)))
    {
        2
    } else {
        1
    }
}
pub fn cycle(career: Career, bag: Bag) -> Option<u16> {
    (hands(career, bag) == 2).then(|| {
        BASE_PAIR_TICKS
            + if bag.weapon == Some(Item::Cesti) {
                CESTI.client_delay
            } else {
                0
            }
    })
}
/// Clone-and-publish career and one-time kit together. Existing staff is retained;
/// adoption never equips/replaces it or clears progress and ability timers.
pub fn adopt(
    career: &mut Career,
    bag: &mut Bag,
    context: ChangeContext,
    journey: crate::journey::Journey,
) -> Result<bool, String> {
    bag.validate(journey)?;
    crate::job_content::strike_damage(
        *career,
        *bag,
        Default::default(),
        crate::roles::Role::Medic,
    )?;
    let mut next_career = *career;
    let mut next_bag = *bag;
    if !next_career.adopt_hand_to_hand(context)? {
        return Ok(false);
    }
    if !next_bag.add(Item::Cesti, 1) {
        return Ok(false);
    }
    next_bag.validate(journey)?;
    crate::job_content::strike_damage(
        next_career,
        next_bag,
        Default::default(),
        crate::roles::Role::Medic,
    )?;
    *career = next_career;
    *bag = next_bag;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn context() -> ChangeContext {
        ChangeContext {
            alive: true,
            at_job_change_location: true,
            ..Default::default()
        }
    }
    #[test]
    fn hand_to_hand_adoption_is_atomic_once_and_preserves_old_equipment() {
        let mut career = Career::start_timed(Job::Monk).unwrap();
        let rules = crate::job_content::rules_for(career).unwrap();
        career.award(1, rules).unwrap();
        let old = career.encode(rules).unwrap();
        let mut bag = Bag::default();
        assert!(bag.add(Item::OnionStaff, 1));
        assert!(bag.equip(Some(Item::OnionStaff), career));
        let original_bag = bag;
        assert!(!adopt(
            &mut career,
            &mut bag,
            Default::default(),
            Default::default()
        )
        .unwrap());
        assert_eq!(bag, original_bag);
        assert!(adopt(&mut career, &mut bag, context(), Default::default()).unwrap());
        assert_eq!(bag.weapon, Some(Item::OnionStaff));
        assert_eq!(bag.count(Item::Cesti), 1);
        let encoded = career.encode(rules).unwrap();
        assert_eq!(&encoded[..4], &14u32.to_le_bytes());
        assert_eq!(&encoded[4..168], &old[4..168]);
        assert_eq!(&encoded[176..], &old[176..]);
        assert_eq!(Career::decode(&encoded, rules).unwrap(), career);
        assert!(!career.training_actions_allowed());
        assert!(bag.equip(Some(Item::Cesti), career));
        assert_eq!(
            crate::job_content::strike_damage(
                career,
                bag,
                Default::default(),
                crate::roles::Role::Medic
            )
            .unwrap(),
            29
        );
        assert_eq!(cycle(career, bag), Some(528));
        assert!(bag.equip(None, career));
        assert!(bag.remove(Item::Cesti, 1));
        let before = (career, bag);
        assert!(!adopt(&mut career, &mut bag, context(), Default::default()).unwrap());
        assert_eq!((career, bag), before);
        assert!(career.adopt_upgrade_rules(context()).unwrap());
        assert!(career.hand_to_hand_enabled());
        assert_eq!(&career.encode(rules).unwrap()[..4], &15u32.to_le_bytes());
        assert_eq!(cycle(career, bag), Some(480));
    }
    #[test]
    fn hand_to_hand_rejects_old_rules_wrong_job_and_full_bag_without_grant() {
        let mut career = Career::start_timed(Job::Monk).unwrap();
        let mut bag = Bag::default();
        for item in [
            Item::CureScroll,
            Item::StoneScroll,
            Item::OnionSword,
            Item::BronzeSword,
            Item::OnionDagger,
            Item::OnionRod,
            Item::OnionStaff,
        ] {
            assert!(bag.add(item, 1));
        }
        let before = (career, bag);
        assert!(!adopt(&mut career, &mut bag, context(), Default::default()).unwrap());
        assert_eq!((career, bag), before);
        for job in Job::ALL.into_iter().filter(|j| *j != Job::Monk) {
            let mut career = Career::start_timed(job).unwrap();
            let mut bag = Bag::default();
            assert!(!adopt(&mut career, &mut bag, context(), Default::default()).unwrap());
            assert_eq!(bag.count(Item::Cesti), 0);
        }
        let mut career = Career::start_equipped(Job::Monk).unwrap();
        let mut bag = Bag::default();
        assert!(!adopt(&mut career, &mut bag, context(), Default::default()).unwrap());
        assert!(bag.add(Item::Cesti, 1));
        assert!(!bag.equip(Some(Item::Cesti), career));
        assert!(crate::job_content::strike_damage(
            career,
            bag,
            Default::default(),
            crate::roles::Role::Medic
        )
        .is_err());
    }
    #[test]
    fn hand_to_hand_cesti_catalog_matches_owned_additive_record() {
        use std::io::{Read, Seek, SeekFrom};
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let read = |path: &str| {
            let mut f = std::fs::File::open(root.join(path)).unwrap();
            f.seek(SeekFrom::Start(
                u64::from(CESTI.item as u32 - 16384) * formats::weapon::RECORD_SIZE as u64,
            ))
            .unwrap();
            let mut b = vec![0; formats::weapon::RECORD_SIZE];
            f.read_exact(&mut b).unwrap();
            b
        };
        let record = formats::weapon::HandToHandRecord::decode_pair(
            &read("ROM/118/108.DAT"),
            &read("ROM/0/6.DAT"),
            CESTI.item as u32,
        )
        .unwrap();
        assert_eq!(
            (
                record.damage_bonus,
                record.delay_bonus,
                record.level_raw,
                record.jobs_raw
            ),
            (
                CESTI.damage,
                CESTI.client_delay,
                u16::from(CESTI.level),
                CESTI.jobs
            )
        );
        assert_eq!(record.name_bytes, CESTI.item.label().as_bytes());
        assert_ne!(
            (record.damage_raw, record.delay_raw),
            (CESTI.damage, CESTI.client_delay)
        );
    }
}
