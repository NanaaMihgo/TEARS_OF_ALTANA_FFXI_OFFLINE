//! Calibrated data for the next authored starter-gear progression step.
//! Explicit hunt reward adopts new rules; schema10 identity remains frozen.
//! Upgrade means greater base DMG under our current authored hit policy;
//! retail DPS, delay timing, prices, shops and reward tables are not claimed.
use crate::jobs::Job;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Upgrade {
    pub item_id: u32,
    pub name: &'static str,
    pub level: u8,
    pub jobs: u32,
    pub damage: u16,
    pub client_delay: u16,
}
pub const UPGRADES: [Upgrade; 3] = [
    Upgrade {
        item_id: 16465,
        name: "Bronze Knife",
        level: 1,
        jobs: 0x000e7dc2,
        damage: 4,
        client_delay: 195,
    },
    Upgrade {
        item_id: 16535,
        name: "Bronze Sword",
        level: 1,
        jobs: 0x00416de2,
        damage: 6,
        client_delay: 231,
    },
    Upgrade {
        item_id: 17088,
        name: "Ash Staff",
        level: 1,
        jobs: 0x0030863e,
        damage: 5,
        client_delay: 366,
    },
];
/// Authored offer selection for all six initial jobs, not retail shop policy.
pub fn for_job(job: Job) -> &'static Upgrade {
    match job {
        Job::Warrior | Job::RedMage => &UPGRADES[1],
        Job::Thief => &UPGRADES[0],
        Job::Monk | Job::WhiteMage | Job::BlackMage => &UPGRADES[2],
        // Paladin's ordinary weapon is a sword, so it takes the sword offer.
        Job::Paladin => &UPGRADES[1],
        // No authored offer for the remaining roster-only jobs yet; the
        // availability gate refuses them before this offer can be reached.
        _ => &UPGRADES[0],
    }
}
/// Validate the entire next catalog before any future runtime publisher uses it.
pub fn validate() -> Result<(), String> {
    for (index, offer) in UPGRADES.iter().enumerate() {
        if !(16384..23040).contains(&offer.item_id)
            || UPGRADES[..index]
                .iter()
                .any(|other| other.item_id == offer.item_id)
            || offer.name.is_empty()
            || offer.name.len() > 32
            || offer.name.chars().any(char::is_control)
            || offer.level != 1
            || offer.jobs == 0
            || offer.jobs & !0x007ffffe != 0
            || offer.damage == 0
            || offer.client_delay == 0
        {
            return Err("Invalid starter upgrade catalog.".into());
        }
        if let Some(current) = crate::equipment::WEAPONS
            .iter()
            .find(|weapon| weapon.item as u32 == offer.item_id)
        {
            if (
                current.item.label(),
                current.level,
                current.jobs,
                current.damage,
                current.client_delay,
            ) != (
                offer.name,
                offer.level,
                offer.jobs,
                offer.damage,
                offer.client_delay,
            ) {
                return Err("Upgrade catalog contradicts current equipment.".into());
            }
        }
    }
    for job in Job::ALL {
        let offer = for_job(job);
        let starter = crate::equipment::definition(crate::equipment::starter(job))
            .ok_or("Missing starter equipment.")?;
        if offer.jobs & (1 << job as u8) == 0
            || offer.damage <= starter.damage
            || offer.item_id == starter.item as u32
        {
            return Err(
                "Starter upgrade is ineligible or does not improve authored base damage.".into(),
            );
        }
    }
    Ok(())
}

/// Saved schema11 binds the catalog, per-job reward and one-time claim policy.
pub fn identity() -> u64 {
    static ID: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *ID.get_or_init(|| {
        let mut bytes = b"own-hunt-weapon-v1-completed-hunt-once-unequipped".to_vec();
        bytes.extend(crate::equipment::identity().to_le_bytes());
        for offer in UPGRADES {
            bytes.extend(offer.item_id.to_le_bytes());
            bytes.push(offer.level);
            bytes.extend(offer.jobs.to_le_bytes());
            bytes.extend(offer.damage.to_le_bytes());
            bytes.extend(offer.client_delay.to_le_bytes());
        }
        for job in Job::ALL {
            bytes.extend(for_job(job).item_id.to_le_bytes());
        }
        bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
    })
}
/// Publish career marker and reward together, only after all validation succeeds.
pub fn claim(
    career: &mut crate::jobs::Career,
    bag: &mut crate::inventory::Bag,
    context: crate::jobs::ChangeContext,
    journey: crate::journey::Journey,
) -> Result<bool, String> {
    validate()?;
    bag.validate(journey)?;
    crate::job_content::strike_damage(
        *career,
        *bag,
        Default::default(),
        crate::roles::Role::Medic,
    )?;
    if journey != crate::journey::Journey::ForestCleared {
        return Ok(false);
    }
    let mut next_career = *career;
    let mut next_bag = *bag;
    if !next_career.adopt_upgrade_rules(context)? {
        return Ok(false);
    }
    let job = next_career.main().ok_or("Missing reward job.")?;
    let item = crate::inventory::Item::decode(for_job(job).item_id)?;
    if !next_bag.add(item, 1) {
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
    #[test]
    fn hunt_rewards_are_atomic_once_for_all_jobs_and_preserve_saved_fields() {
        use crate::{
            inventory::{Bag, Item},
            jobs::{Career, ChangeContext},
            journey::Journey,
        };
        let context = ChangeContext {
            alive: true,
            at_job_change_location: true,
            ..Default::default()
        };
        assert_eq!(crate::equipment::identity(), 0x9b77013b1c0cbf19);
        assert_ne!(identity(), crate::equipment::identity());
        for job in Job::ALL {
            let mut career = Career::start_equipped(job).unwrap();
            career
                .award(100, crate::job_content::rules_for(career).unwrap())
                .unwrap();
            let mut bag = Bag::default();
            assert!(bag.add(crate::equipment::starter(job), 1));
            let before = (career, bag);
            assert!(!claim(&mut career, &mut bag, context, Journey::Complete).unwrap());
            assert_eq!((career, bag), before);
            assert!(!claim(
                &mut career,
                &mut bag,
                Default::default(),
                Journey::ForestCleared
            )
            .unwrap());
            assert_eq!((career, bag), before);
            let old = career
                .encode(crate::job_content::rules_for(career).unwrap())
                .unwrap();
            assert!(claim(&mut career, &mut bag, context, Journey::ForestCleared).unwrap());
            let new = career
                .encode(crate::job_content::rules_for(career).unwrap())
                .unwrap();
            assert_eq!(&new[..4], &11u32.to_le_bytes());
            assert_eq!(&old[4..168], &new[4..168]);
            assert_eq!(&old[176..], &new[176..]);
            let item = Item::decode(for_job(job).item_id).unwrap();
            assert_eq!(bag.count(item), 1);
            assert_eq!(bag.count(crate::equipment::starter(job)), 1);
            assert!(crate::equipment::allowed(career, item));
            let once = (career, bag);
            assert!(!claim(&mut career, &mut bag, context, Journey::ForestCleared).unwrap());
            assert_eq!((career, bag), once);
            assert!(bag.remove(item, 1));
            assert!(!claim(&mut career, &mut bag, context, Journey::ForestCleared).unwrap());
            assert_eq!(bag.count(item), 0);
            assert_eq!(
                crate::jobs::Career::decode(&new, crate::job_content::rules_for(career).unwrap())
                    .unwrap(),
                career
            );
        }
        let mut career = Career::start_equipped(Job::Monk).unwrap();
        let mut full = Bag::default();
        for weapon in crate::equipment::WEAPONS {
            assert!(full.add(weapon.item, 1));
        }
        assert!(full.add(Item::TrailToken, 1));
        let before = (career, full);
        assert!(!claim(&mut career, &mut full, context, Journey::ForestCleared).unwrap());
        assert_eq!((career, full), before);
        let mut future = Bag::default();
        assert!(future.add(Item::AshStaff, 1));
        let before = (career, future);
        assert!(claim(&mut career, &mut future, context, Journey::ForestCleared).is_err());
        assert_eq!((career, future), before);
    }
    #[test]
    fn every_initial_job_has_an_eligible_distinct_base_damage_upgrade_without_changing_current_rules(
    ) {
        validate().unwrap();
        for job in Job::ALL {
            let career = crate::jobs::Career::start_equipped(job).unwrap();
            let bytes = career
                .encode(crate::job_content::rules_for(career).unwrap())
                .unwrap();
            assert_eq!(&bytes[..4], &10u32.to_le_bytes());
            let offer = for_job(job);
            assert_ne!(offer.item_id, crate::equipment::starter(job) as u32);
        }
        assert_eq!(crate::equipment::WEAPONS.len(), 6);
        assert!(!crate::equipment::allowed(
            crate::jobs::Career::start_equipped(Job::Monk).unwrap(),
            crate::inventory::Item::AshStaff
        ));
        assert_eq!(for_job(Job::Monk), for_job(Job::BlackMage));
        assert_eq!(for_job(Job::WhiteMage).item_id, 17088);
        assert_eq!(for_job(Job::Thief).item_id, 16465);
    }
    #[test]
    fn upgrade_catalog_matches_owned_localized_metadata_and_independent_job_dictionary_when_available(
    ) {
        use std::io::{Read, Seek, SeekFrom};
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let tables = formats::ftable::FileTables::open(&root).unwrap();
        let path =
            |slot| formats::ftable::FileTables::path_for(&root, &tables.resolve(slot).unwrap());
        let read = |slot, id: u32| {
            let mut file = std::fs::File::open(path(slot)).unwrap();
            assert_eq!(
                file.metadata().unwrap().len(),
                6656 * formats::weapon::RECORD_SIZE as u64
            );
            file.seek(SeekFrom::Start(
                u64::from(id - 16384) * formats::weapon::RECORD_SIZE as u64,
            ))
            .unwrap();
            let mut bytes = vec![0; formats::weapon::RECORD_SIZE];
            file.read_exact(&mut bytes).unwrap();
            bytes
        };
        let jobs =
            formats::job_names::JobNames::decode(&std::fs::read(path(55467)).unwrap()).unwrap();
        for offer in UPGRADES {
            let record = formats::weapon::WeaponRecord::decode_pair(
                &read(75, offer.item_id),
                &read(6, offer.item_id),
                offer.item_id,
            )
            .unwrap();
            assert_eq!(record.name_bytes, offer.name.as_bytes());
            assert_eq!(
                (
                    record.level_raw,
                    record.jobs_raw,
                    record.damage,
                    record.delay
                ),
                (
                    u16::from(offer.level),
                    offer.jobs,
                    offer.damage,
                    offer.client_delay
                )
            );
            let inferred = jobs.infer_weapon_jobs(record.jobs_raw).unwrap();
            for job in Job::ALL {
                assert_eq!(
                    offer.jobs & (1 << job as u8) != 0,
                    inferred.iter().any(|row| row.ordinal == job as u8)
                );
                if for_job(job).item_id == offer.item_id {
                    assert!(inferred.iter().any(|row| row.ordinal == job as u8));
                }
            }
        }
    }
}
