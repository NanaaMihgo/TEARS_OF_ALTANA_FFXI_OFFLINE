//! Bounded starter weapons observed in the owned localized client resources.
//! Job masks use the explicit name-row inference documented in provenance.
//! Kit selection and melee damage integration are authored gameplay policy;
//! retail formulas, delay timing, dual wield and model mapping remain open.
use crate::{
    inventory::Item,
    jobs::{Career, Job},
};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug)]
pub struct Weapon {
    pub item: Item,
    pub level: u8,
    pub jobs: u32,
    /// Owned description DMG; Cesti is an additive bonus, not its stored raw DMG.
    pub damage: u16,
    /// Owned description delay; Cesti is additive. Use weapon_timing for cadence.
    pub client_delay: u16,
}
pub const WEAPONS: [Weapon; 6] = [
    Weapon {
        item: Item::BronzeKnife,
        level: 1,
        jobs: 0x000e7dc2,
        damage: 4,
        client_delay: 195,
    },
    Weapon {
        item: Item::OnionDagger,
        level: 1,
        jobs: 0x0030fff2,
        damage: 3,
        client_delay: 193,
    },
    Weapon {
        item: Item::OnionSword,
        level: 1,
        jobs: 0x00436fe2,
        damage: 5,
        client_delay: 228,
    },
    Weapon {
        item: Item::BronzeSword,
        level: 1,
        jobs: 0x00416de2,
        damage: 6,
        client_delay: 231,
    },
    Weapon {
        item: Item::OnionRod,
        level: 1,
        jobs: 0x00308018,
        damage: 3,
        client_delay: 288,
    },
    Weapon {
        item: Item::OnionStaff,
        level: 1,
        jobs: 0x0030863e,
        damage: 4,
        client_delay: 366,
    },
];
// Keep WEAPONS and identity() frozen for saved schema10 records.
pub const ASH_STAFF: Weapon = Weapon {
    item: Item::AshStaff,
    level: crate::equipment_upgrades::UPGRADES[2].level,
    jobs: crate::equipment_upgrades::UPGRADES[2].jobs,
    damage: crate::equipment_upgrades::UPGRADES[2].damage,
    client_delay: crate::equipment_upgrades::UPGRADES[2].client_delay,
};
pub fn all_weapons() -> impl Iterator<Item = &'static Weapon> {
    WEAPONS
        .iter()
        .chain(std::iter::once(&ASH_STAFF))
        .chain(std::iter::once(&crate::hand_to_hand::CESTI))
        .chain(crate::midgame::WEAPONS.iter())
        .chain(
            crate::progression_weapons::weapons()
                .expect("validated progression weapons")
                .iter(),
        )
        .chain(
            crate::family_weapons::weapons()
                .expect("validated melee family weapons")
                .iter(),
        )
        .chain(crate::artifact_chains::weapon_catalog().iter())
        .chain(crate::paladin_rewards::weapon_catalog().iter())
        .chain(crate::dark_knight_rewards::weapon_catalog().iter())
        .chain(crate::samurai_rewards::weapon_catalog().iter())
        .chain(crate::beastmaster_gear::weapon_catalog().iter())
        .chain(crate::dragoon_gear::weapon_catalog().iter())
        .chain(crate::summoner_gear::weapon_catalog().iter())
        .chain(crate::bard_items::weapon_catalog().iter())
        .chain(crate::ninja_gear::weapon_catalog().iter())
        .chain(crate::blue_gear::weapon_catalog().iter())
        .chain(std::iter::once(&crate::puppetmaster_stringing::WEAPON))
        .chain(crate::gear_extensions::weapon_catalog().iter())
        .chain(
            crate::blade_gear::weapons()
                .expect("validated blade gear")
                .iter(),
        )
        // re816: Children of the Rune's Sowilo Claymore.
        .chain(std::iter::once(&crate::soa::SOWILO_CLAYMORE))
        // The kept Assault and Vigil weapons (`kept_gear`).
        .chain(crate::kept_gear::weapon_catalog().iter())
}
pub fn definition(item: Item) -> Option<&'static Weapon> {
    // The kept weapons are by far the most: by their index.
    crate::kept_gear::weapon_definition(item)
        .or_else(|| all_weapons().find(|weapon| weapon.item == item))
}
/// Preserve the historical timing vocabulary; independent later weapons use
/// their contextual extension without broadening old structural admission.
pub(crate) fn legacy_timing_weapons() -> impl Iterator<Item = &'static Weapon> {
    all_weapons().filter(|weapon| !crate::puppetmaster_stringing::is_weapon(weapon.item))
}
pub fn starter(job: Job) -> Item {
    match job {
        Job::Warrior | Job::RedMage => Item::OnionSword,
        Job::Monk | Job::BlackMage | Job::Summoner => Item::OnionStaff,
        Job::WhiteMage => Item::OnionRod,
        Job::Thief => Item::OnionDagger,
        // Paladin is authored: it starts with the sword its ranks are built around.
        Job::Paladin => Item::BronzeSword,
        Job::DarkKnight => Item::BronzeZaghnal,
        Job::Ranger => Item::BronzeKnife,
        // Gated Dancer: the dagger its ranks are built around (authored).
        Job::Dancer => Item::BronzeKnife,
        // Gated Scholar: the staff its ranks are built around (authored).
        Job::Scholar => Item::OnionStaff,
        Job::Samurai => Item::InitiateGreatKatana,
        Job::Beastmaster => Item::BronzeAxe,
        Job::Dragoon => Item::Harpoon,
        // The remaining roster-only jobs have no authored starter pack yet, so they
        // fall back to the generic Onion Sword. The availability gate refuses to
        // start them before their own pack lands, so this is a total-function
        // fallback rather than a claim about their kit.
        Job::Bard | Job::Ninja | Job::BlueMage | Job::Corsair | Job::Puppetmaster => {
            Item::OnionSword
        }
        // re795: the level-1 weapons whose owned job bits include them: the
        // Onion Rod (club) for Geomancer, the Onion Sword for Rune Fencer.
        Job::Geomancer => Item::OnionRod,
        Job::RuneFencer => Item::OnionSword,
    }
}
/// A new San d'Oria character starts with the same basic weapon kit except for
/// Monk, whose ordinary weapon is unarmed hand-to-hand. Keep `starter` frozen
/// for older careers and non-campaign starts that already use the Onion Staff.
pub fn campaign_starter(job: Job) -> Option<Item> {
    (job != Job::Monk).then(|| starter(job))
}
/// Contextual fresh initialization only. Legacy starter APIs/identities and
/// existing saved careers retain their original kit. PUP starts unarmed and
/// receives no earned automaton ownership from this selection.
pub fn fresh_starter(job: Job, campaign: bool) -> Option<Item> {
    if job == Job::Puppetmaster {
        None
    } else if campaign {
        campaign_starter(job)
    } else {
        Some(starter(job))
    }
}
/// Atomic explicit adoption; the saved equipment identity records that the kit
/// was granted, even after its weapon is later spent or removed.
pub fn adopt(
    career: &mut Career,
    bag: &mut crate::inventory::Bag,
    context: crate::jobs::ChangeContext,
    journey: crate::journey::Journey,
) -> Result<bool, String> {
    bag.validate(journey)?;
    // Reject even unequipped future items in an older saved ruleset.
    crate::job_content::strike_damage(
        *career,
        *bag,
        Default::default(),
        crate::roles::Role::Medic,
    )?;
    let mut next_career = *career;
    let mut next_bag = *bag;
    if !next_career.adopt_equipment_rules(context)? {
        return Ok(false);
    }
    let job = next_career
        .main()
        .ok_or("Select a job before enabling equipment.")?;
    if !next_bag.add(starter(job), 1) {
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
pub fn identity() -> u64 {
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| {
        let mut bytes = b"own-starter-equipment-v1-add-base-damage".to_vec();
        bytes.extend(crate::spellbook::cast_mechanics_identity().to_le_bytes());
        bytes.extend(crate::job_content::combat_identity().to_le_bytes());
        for w in WEAPONS {
            bytes.extend((w.item as u32).to_le_bytes());
            bytes.push(w.level);
            bytes.extend(w.jobs.to_le_bytes());
            bytes.extend(w.damage.to_le_bytes());
            bytes.extend(w.client_delay.to_le_bytes());
        }
        for job in Job::ALL {
            bytes.extend((starter(job) as u32).to_le_bytes());
        }
        bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
    })
}
pub fn allowed(career: Career, item: Item) -> bool {
    if crate::midgame::is_hand_to_hand(item)
        && !career.hand_to_hand_enabled()
        && !crate::campaign_timing::enabled(career)
    {
        return false;
    }
    if item == Item::AshStaff && !career.upgrades_enabled() {
        return false;
    }
    if item == Item::TrainingBlade {
        return crate::job_content::blade_allowed(career);
    }
    let Some(w) = definition(item) else {
        return false;
    };
    let Some(job) = career.main().filter(|_| career.equipment_enabled()) else {
        return false;
    };
    w.jobs & (1 << job as u8) != 0
        && crate::job_content::rules_for(career)
            .and_then(|rules| career.progress(job, rules))
            .is_ok_and(|progress| progress.level >= w.level)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dragoon_starts_with_the_existing_level_one_native_harpoon() {
        let c = Career::start_equipped(Job::Dragoon).unwrap();
        assert_eq!(starter(Job::Dragoon), Item::Harpoon);
        assert_eq!(campaign_starter(Job::Dragoon), Some(Item::Harpoon));
        assert_eq!(definition(Item::Harpoon).unwrap().level, 1);
        assert!(allowed(c, Item::Harpoon));
    }
    #[test]
    fn adoption_preserves_career_fields_and_rolls_back_validation_failures() {
        let context = crate::jobs::ChangeContext {
            alive: true,
            at_job_change_location: true,
            ..Default::default()
        };
        let rules = crate::job_content::real_spell_rules().unwrap();
        let mut career = Career::start_real_cast(Job::WhiteMage).unwrap();
        career.award(100, rules).unwrap();
        career
            .learn(crate::jobs::SpellId::new(1).unwrap(), rules)
            .unwrap();
        assert!(career.begin_benediction());
        let old = career.encode(rules).unwrap();
        let mut bag = crate::inventory::Bag::default();
        let before = (career, bag);
        assert!(!adopt(
            &mut career,
            &mut bag,
            Default::default(),
            Default::default()
        )
        .unwrap());
        assert_eq!((career, bag), before);
        bag.stacks[7] = bag.stacks[0];
        let bad = (career, bag);
        assert!(adopt(&mut career, &mut bag, context, Default::default()).is_err());
        assert_eq!((career, bag), bad);
        bag = before.1;
        assert!(adopt(&mut career, &mut bag, context, Default::default()).unwrap());
        let new = career.encode(rules).unwrap();
        assert_eq!(&new[4..168], &old[4..168]);
        assert_eq!(&new[176..], &old[176..]);
        assert_eq!(bag.count(Item::OnionRod), 1);
        for mut old in [
            Career::default(),
            Career::start_real(Job::WhiteMage).unwrap(),
            Career::start(Job::WhiteMage, crate::job_content::prototype().unwrap()),
        ] {
            let mut bag = crate::inventory::Bag::default();
            let before = (old, bag);
            assert!(!adopt(&mut old, &mut bag, context, Default::default()).unwrap());
            assert_eq!((old, bag), before);
        }
    }
    #[test]
    fn kits_masks_owned_counts_and_saved_epoch_are_enforced() {
        for job in Job::ALL {
            let career = Career::start_equipped(job).unwrap();
            assert!(allowed(career, starter(job)));
            assert!(!allowed(
                Career::start_real_cast(job).unwrap(),
                starter(job)
            ));
            let bytes = career
                .encode(crate::job_content::rules_for(career).unwrap())
                .unwrap();
            assert_eq!(u32::from_le_bytes(bytes[..4].try_into().unwrap()), 10);
            assert_eq!(
                Career::decode(&bytes, crate::job_content::rules_for(career).unwrap()).unwrap(),
                career
            );
        }
        let warrior = Career::start_equipped(Job::Warrior).unwrap();
        let white = Career::start_equipped(Job::WhiteMage).unwrap();
        assert!(allowed(warrior, Item::BronzeSword));
        assert!(!allowed(white, Item::BronzeSword));
        assert!(allowed(white, Item::OnionRod));
        assert!(!allowed(warrior, Item::CureScroll));
        assert_ne!(identity(), crate::spellbook::cast_mechanics_identity());
    }

    #[test]
    fn campaign_monk_starts_with_natural_hand_to_hand_without_rewriting_legacy_kit() {
        assert_eq!(campaign_starter(Job::Monk), None);
        assert_eq!(starter(Job::Monk), Item::OnionStaff);
        for job in [
            Job::Warrior,
            Job::WhiteMage,
            Job::BlackMage,
            Job::RedMage,
            Job::Thief,
        ] {
            assert_eq!(campaign_starter(job), Some(starter(job)));
        }
    }
    #[test]
    fn definitions_match_owned_localized_records_when_available() {
        use std::io::{Read, Seek, SeekFrom};
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let tables = formats::ftable::FileTables::open(&root).unwrap();
        let read = |slot, item: u32| {
            let mut f = std::fs::File::open(formats::ftable::FileTables::path_for(
                &root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap();
            f.seek(SeekFrom::Start(
                u64::from(item - 16384) * formats::weapon::RECORD_SIZE as u64,
            ))
            .unwrap();
            let mut b = vec![0; formats::weapon::RECORD_SIZE];
            f.read_exact(&mut b).unwrap();
            b
        };
        let names = formats::job_names::JobNames::decode(
            &std::fs::read(formats::ftable::FileTables::path_for(
                &root,
                &tables.resolve(55467).unwrap(),
            ))
            .unwrap(),
        )
        .unwrap();
        for w in WEAPONS {
            let id = w.item as u32;
            let record =
                formats::weapon::WeaponRecord::decode_pair(&read(75, id), &read(6, id), id)
                    .unwrap();
            assert_eq!(record.name_bytes, w.item.label().as_bytes());
            assert_eq!(
                (
                    record.level_raw,
                    record.jobs_raw,
                    record.damage,
                    record.delay
                ),
                (u16::from(w.level), w.jobs, w.damage, w.client_delay)
            );
            let inferred = names.infer_weapon_jobs(w.jobs).unwrap();
            for job in Job::ALL {
                assert_eq!(
                    allowed(Career::start_equipped(job).unwrap(), w.item),
                    inferred
                        .iter()
                        .any(|inferred| inferred.ordinal == job as u8)
                );
            }
        }
    }
}

#[cfg(test)]
mod fresh_starter_tests {
    use super::*;
    #[test]
    fn puppetmaster_contextual_fresh_starter_preserves_legacy_functions_and_identity() {
        let identity_before = identity();
        for job in Job::ROSTER {
            let legacy = starter(job);
            let campaign = campaign_starter(job);
            assert_eq!(
                fresh_starter(job, true),
                if job == Job::Puppetmaster {
                    None
                } else {
                    campaign
                }
            );
            assert_eq!(
                fresh_starter(job, false),
                if job == Job::Puppetmaster {
                    None
                } else {
                    Some(legacy)
                }
            );
            assert_eq!(starter(job), legacy);
            assert_eq!(campaign_starter(job), campaign);
        }
        assert_eq!(starter(Job::Puppetmaster), Item::OnionSword);
        assert_eq!(campaign_starter(Job::Puppetmaster), Some(Item::OnionSword));
        assert_eq!(identity(), identity_before);
    }
}
