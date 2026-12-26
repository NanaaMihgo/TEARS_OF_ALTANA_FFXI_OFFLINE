//! Additive permissions for the next individually admitted jobs. These rows do
//! not rewrite Wave B's source, supplier prices or saved item identity.
use crate::{gear_extensions, inventory::Item, jobs::Job, melee_skills::Skill};
pub const SOURCE: &str = include_str!("../content/campaign/martial-gear-access.txt");
pub const FROZEN_GEAR_IDENTITY: u64 = 0x40289c02c3a01c04;
pub const DARK_KNIGHT_MASK: u32 = 1 << Job::DarkKnight as u8;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Permission {
    pub item: Item,
    pub family: Skill,
    pub original_jobs: u32,
}
pub const PERMISSIONS: [Permission; 2] = [
    Permission {
        item: Item::TerminalGreatsword,
        family: Skill::GreatSword,
        original_jobs: 0x00000002,
    },
    Permission {
        item: Item::TerminalScythe,
        family: Skill::Scythe,
        original_jobs: 0x00000012,
    },
];
pub const RANGER_MASK: u32 = 1 << Job::Ranger as u8;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangerPermission {
    pub item: Item,
    pub original_jobs: u32,
}
pub const RANGER_PERMISSIONS: [RangerPermission; 12] = [
    RangerPermission {
        item: Item::TerminalDagger,
        original_jobs: 0xf2,
    },
    RangerPermission {
        item: Item::TerminalSword,
        original_jobs: 0xe2,
    },
    RangerPermission {
        item: Item::TerminalAxe,
        original_jobs: 0x02,
    },
    RangerPermission {
        item: Item::TerminalClub,
        original_jobs: 0xfe,
    },
    RangerPermission {
        item: Item::TerminalBow,
        original_jobs: 0xe2,
    },
    RangerPermission {
        item: Item::TerminalCrossbow,
        original_jobs: 0xc2,
    },
    RangerPermission {
        item: Item::TerminalGun,
        original_jobs: 0xc2,
    },
    RangerPermission {
        item: Item::TerminalReturning,
        original_jobs: 0xfe,
    },
    RangerPermission {
        item: Item::TerminalThrown,
        original_jobs: 0xfe,
    },
    RangerPermission {
        item: Item::TerminalArrow,
        original_jobs: 0xe2,
    },
    RangerPermission {
        item: Item::TerminalBolt,
        original_jobs: 0xc2,
    },
    RangerPermission {
        item: Item::TerminalBullet,
        original_jobs: 0xc2,
    },
];
pub const SAMURAI_MASK: u32 = 1 << Job::Samurai as u8;
pub const SAMURAI_PERMISSIONS: [RangerPermission; 10] = [
    RangerPermission {
        item: Item::TerminalCesti,
        original_jobs: 0xc6,
    },
    RangerPermission {
        item: Item::TerminalDagger,
        original_jobs: 0xf2,
    },
    RangerPermission {
        item: Item::TerminalSword,
        original_jobs: 0xe2,
    },
    RangerPermission {
        item: Item::TerminalPolearm,
        original_jobs: 0x02,
    },
    RangerPermission {
        item: Item::TerminalClub,
        original_jobs: 0xfe,
    },
    RangerPermission {
        item: Item::TerminalStaff,
        original_jobs: 0x9e,
    },
    RangerPermission {
        item: Item::TerminalBow,
        original_jobs: 0xe2,
    },
    RangerPermission {
        item: Item::TerminalReturning,
        original_jobs: 0xfe,
    },
    RangerPermission {
        item: Item::TerminalThrown,
        original_jobs: 0xfe,
    },
    RangerPermission {
        item: Item::TerminalArrow,
        original_jobs: 0xe2,
    },
];
fn validate_source(source: &str) -> Result<(), String> {
    if !source.lines().filter(|line| !line.is_empty() && !line.starts_with('#')).eq([
        "FFXI_MARTIAL_GEAR_ACCESS 1",
        "policy additive-DRK-RNG-SAM-only frozen-WaveB-identity40289c02c3a01c04 ordinary-paid-stock owned-level75-equipment",
        "allow 40079 drk 75 greatsword 00000002 00000100 17776714 135000",
        "allow 40082 drk 75 scythe 00000012 00000100 17776714 135000",
        "allow 40077 rng 75 dagger 000000f2 00000800 17776714 108000",
        "allow 40078 rng 75 sword 000000e2 00000800 17776714 111500",
        "allow 40080 rng 75 axe 00000002 00000800 17776714 115000",
        "allow 40084 rng 75 club 000000fe 00000800 17776714 111000",
        "allow 40086 rng 75 Bow 000000e2 00000800 17776714 126000",
        "allow 40087 rng 75 Crossbow 000000c2 00000800 17776714 114000",
        "allow 40088 rng 75 Gun 000000c2 00000800 17776714 118000",
        "allow 40089 rng 75 Returning 000000fe 00000800 17776714 110000",
        "allow 40090 rng 75 Thrown 000000fe 00000800 17776714 120",
        "allow 40091 rng 75 Arrow 000000e2 00000800 17776714 150",
        "allow 40092 rng 75 Bolt 000000c2 00000800 17776714 186",
        "allow 40093 rng 75 Bullet 000000c2 00000800 17776714 204",
        "allow 40076 sam 75 h2h 000000c6 00001000 17776714 101000",
        "allow 40077 sam 75 dagger 000000f2 00001000 17776714 108000",
        "allow 40078 sam 75 sword 000000e2 00001000 17776714 111500",
        "allow 40083 sam 75 polearm 00000002 00001000 17776714 129000",
        "allow 40084 sam 75 club 000000fe 00001000 17776714 111000",
        "allow 40085 sam 75 staff 0000009e 00001000 17776714 122500",
        "allow 40086 sam 75 Bow 000000e2 00001000 17776714 126000",
        "allow 40089 sam 75 Returning 000000fe 00001000 17776714 110000",
        "allow 40090 sam 75 Thrown 000000fe 00001000 17776714 120",
        "allow 40091 sam 75 Arrow 000000e2 00001000 17776714 150",
    ]) {
        return Err("Unknown additive martial gear permission policy".into());
    }
    Ok(())
}
pub fn validate_definition() -> Result<(), String> {
    validate_source(SOURCE)
}
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
/// A caller cannot accidentally widen an unrelated row or an already-revised
/// original mask. Definition validation independently checks the frozen source.
pub fn registered_jobs(item: Item, original_jobs: u32) -> u32 {
    let mut jobs = crate::puppetmaster_gear::registered_jobs(
        item,
        crate::summoner_gear::registered_jobs(item, original_jobs),
    );
    if PERMISSIONS
        .iter()
        .any(|row| row.item == item && row.original_jobs == original_jobs)
    {
        jobs |= DARK_KNIGHT_MASK;
    }
    if RANGER_PERMISSIONS
        .iter()
        .any(|row| row.item == item && row.original_jobs == original_jobs)
    {
        jobs |= RANGER_MASK;
    }
    if SAMURAI_PERMISSIONS
        .iter()
        .any(|row| row.item == item && row.original_jobs == original_jobs)
    {
        jobs |= SAMURAI_MASK;
    }
    jobs | crate::beastmaster_gear::registered_jobs(item, original_jobs)
        | crate::dragoon_gear::registered_jobs(item, original_jobs)
}
pub fn validate_runtime() -> Result<(), String> {
    validate_definition()?;
    if gear_extensions::identity() != FROZEN_GEAR_IDENTITY {
        return Err("Martial gear overlay requires the unchanged Wave B source".into());
    }
    for permission in PERMISSIONS {
        let source =
            gear_extensions::definition(permission.item).ok_or("Missing paid terminal weapon")?;
        let registered = crate::equipment::definition(permission.item)
            .ok_or("Unregistered paid terminal weapon")?;
        if source.level != 75
            || source.jobs != permission.original_jobs
            || source.kind != gear_extensions::Kind::Melee(permission.family)
            || source.damage != 90
            || source.delay
                != if permission.family == Skill::GreatSword {
                    456
                } else {
                    501
                }
            || source.buy != 135_000
            || source.supplier() != gear_extensions::WEAPON_SUPPLIER
            || registered.jobs != registered_jobs(source.item, source.jobs)
            || registered.level != source.level
            || registered.damage != source.damage
            || registered.client_delay != source.delay
            || crate::melee_skills::cap(Job::DarkKnight, 75, permission.family) == 0
        {
            return Err("Martial gear permission conflicts with its frozen paid weapon".into());
        }
    }
    for (job, permission) in RANGER_PERMISSIONS
        .into_iter()
        .map(|p| (Job::Ranger, p))
        .chain(SAMURAI_PERMISSIONS.into_iter().map(|p| (Job::Samurai, p)))
    {
        let source =
            gear_extensions::definition(permission.item).ok_or("Missing Ranger terminal stock")?;
        if source.level != 75
            || source.jobs != permission.original_jobs
            || source.supplier() != gear_extensions::WEAPON_SUPPLIER
        {
            return Err("Ranger terminal permission changed its frozen source".into());
        }
        match source.kind {
            gear_extensions::Kind::Melee(skill) => {
                let item = crate::equipment::definition(source.item)
                    .ok_or("Unregistered Ranger melee stock")?;
                if item.jobs != registered_jobs(source.item, source.jobs)
                    || crate::melee_skills::cap(job, 75, skill) == 0
                {
                    return Err("Ranger melee permission has no earned native skill".into());
                }
            }
            gear_extensions::Kind::Ranged(kind) => {
                let skill = match kind {
                    crate::ranged_gear::Kind::Bow | crate::ranged_gear::Kind::Arrow => {
                        Skill::Archery
                    }
                    crate::ranged_gear::Kind::Crossbow
                    | crate::ranged_gear::Kind::Gun
                    | crate::ranged_gear::Kind::Bolt
                    | crate::ranged_gear::Kind::Bullet
                    | crate::ranged_gear::Kind::Cannon
                    | crate::ranged_gear::Kind::Shell => Skill::Marksmanship,
                    crate::ranged_gear::Kind::Returning | crate::ranged_gear::Kind::Thrown => {
                        Skill::Throwing
                    }
                };
                if crate::melee_skills::cap(job, 75, skill) == 0 {
                    return Err("Ranger ranged permission has no earned native skill".into());
                }
                let item = crate::ranged_gear::definition(source.item)
                    .ok_or("Unregistered Ranger ranged stock")?;
                if item.jobs != registered_jobs(source.item, source.jobs)
                    || item.damage != source.damage
                    || item.delay != source.delay
                    || item.buy != source.buy
                {
                    return Err("Ranger ranged permission changed its paid weapon".into());
                }
            }
            _ => return Err("Ranger terminal permission requires a native weapon family".into()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        area::{Actor, Binding, Definition, Role},
        area_shop::Definition as Shop,
        campaign::Campaign,
        currency::Wallet,
        inventory::Bag,
        jobs::Career,
        journey::Journey,
    };
    fn career(job: Job, level: u8) -> Career {
        let mut c = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
        for unlock in [
            Career::unlock_first_limit_break,
            Career::unlock_mountains,
            Career::unlock_crests,
            Career::unlock_clouds,
            Career::unlock_stars,
        ] {
            unlock(&mut c).unwrap();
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
    fn supplier() -> Definition {
        let ordinal = 244;
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|row| row.area == ordinal)
            .unwrap()
            .scene;
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: ordinal,
                entity_slot: 6964,
                entity_source: 1,
                area_source: 1,
            },
            vec![Actor {
                id: gear_extensions::WEAPON_SUPPLIER,
                source_row: 1,
                name: "Coumuna".into(),
                home: glam::Vec3::Z * 2.,
                role: Role::Interactable,
                radius: 0.3,
                height: 1.8,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap()
    }
    #[test]
    fn martial_gear_access_preserves_frozen_stock_and_every_prior_job_mask() {
        validate_runtime().unwrap();
        assert_eq!(gear_extensions::identity(), FROZEN_GEAR_IDENTITY);
        assert_ne!(identity(), 0);
        for row in gear_extensions::rows().unwrap() {
            let Some(weapon) = crate::equipment::definition(row.item) else {
                continue;
            };
            assert_eq!(
                weapon.jobs & 0xfe,
                row.jobs & 0xfe,
                "six jobs and PLD stay unchanged"
            );
            let added = weapon.jobs & !row.jobs;
            let expected = if PERMISSIONS.iter().any(|p| p.item == row.item) {
                DARK_KNIGHT_MASK
            } else {
                0
            } | if RANGER_PERMISSIONS.iter().any(|p| p.item == row.item) {
                RANGER_MASK
            } else {
                0
            } | if SAMURAI_PERMISSIONS.iter().any(|p| p.item == row.item) {
                SAMURAI_MASK
            } else {
                0
            };
            let expected = expected
                | (crate::beastmaster_gear::registered_jobs(row.item, row.jobs) & !row.jobs)
                | (crate::dragoon_gear::registered_jobs(row.item, row.jobs) & !row.jobs)
                | (crate::summoner_gear::registered_jobs(row.item, row.jobs) & !row.jobs)
                | (crate::puppetmaster_gear::registered_jobs(row.item, row.jobs) & !row.jobs);
            assert_eq!(added, expected);
        }
        assert_eq!(
            registered_jobs(Item::TerminalGreatsword, 0x80),
            0x80,
            "a mismatched original row gains nothing"
        );
        assert_eq!(
            registered_jobs(Item::TerminalGreatAxe, 0x02),
            0x02,
            "no blanket weapon grant"
        );
        for forged in [
            SOURCE.replace("drk 75 scythe", "rng 75 scythe"),
            SOURCE.replace("135000", "1"),
        ] {
            assert!(validate_source(&forged).is_err());
        }
    }
    #[test]
    fn martial_gear_access_terminal_weapons_need_real_payment_ownership_and_earned_level() {
        let source = supplier();
        let shop = Shop::new(
            &source,
            gear_extensions::WEAPON_SUPPLIER,
            gear_extensions::offers_for(gear_extensions::WEAPON_SUPPLIER).unwrap(),
        )
        .unwrap();
        for permission in PERMISSIONS {
            let mut c = career(Job::DarkKnight, 75);
            let mut bag = Bag::default();
            bag.enable_loadout(c, Journey::Available).unwrap();
            let mut wallet = Wallet::default().prepare();
            assert!(crate::equipment::allowed(c, permission.item));
            assert!(
                !bag.equip(Some(permission.item), c),
                "a level and job mask do not fabricate ownership"
            );
            let before = (c, bag, wallet);
            assert!(shop
                .trade_character(&mut c, &mut bag, &mut wallet, permission.item, 1, false)
                .is_err());
            assert_eq!((c, bag, wallet), before);
            assert!(wallet.credit(135_000));
            shop.trade_character(&mut c, &mut bag, &mut wallet, permission.item, 1, false)
                .unwrap();
            assert_eq!(wallet.gil(), 0);
            assert_eq!(bag.count(permission.item), 1);
            let before = bag;
            assert!(!bag.equip(Some(permission.item), career(Job::DarkKnight, 74)));
            assert_eq!(bag, before, "level refusal preserves inventory/equipment");
            assert!(!bag.equip(Some(permission.item), career(Job::WhiteMage, 75)));
            assert!(bag.equip(Some(permission.item), c));
            assert_eq!(crate::melee_skills::weapon(bag), permission.family);
            assert!(crate::loadout::two_handed(bag.weapon));
            assert_eq!(bag.equipped(crate::loadout::Slot::Sub), None);
            let before = (c, bag, wallet);
            assert!(shop
                .trade_character(&mut c, &mut bag, &mut wallet, permission.item, 1, true)
                .is_err());
            assert_eq!(
                (c, bag, wallet),
                before,
                "no-resale stock stays non-resalable"
            );
        }
    }
    #[test]
    fn ranger_terminal_stock_requires_payment_ownership_and_earned_level() {
        validate_runtime().unwrap();
        let source = supplier();
        let shop = Shop::new(
            &source,
            gear_extensions::WEAPON_SUPPLIER,
            gear_extensions::offers_for(gear_extensions::WEAPON_SUPPLIER).unwrap(),
        )
        .unwrap();
        for permission in RANGER_PERMISSIONS {
            let mut c = career(Job::Ranger, 75);
            let mut b = Bag::default();
            b.enable_loadout(c, Journey::Available).unwrap();
            let row = gear_extensions::definition(permission.item).unwrap();
            let slot = match row.kind {
                gear_extensions::Kind::Melee(_) => crate::loadout::Slot::Main,
                gear_extensions::Kind::Ranged(kind) => kind.slot(),
                _ => unreachable!(),
            };
            assert!(!b.equip_slot(slot, Some(row.item), c));
            let mut wallet = Wallet::default().prepare();
            let before = (c, b, wallet);
            assert!(shop
                .trade_character(&mut c, &mut b, &mut wallet, row.item, 1, false)
                .is_err());
            assert_eq!((c, b, wallet), before);
            assert!(wallet.credit(row.buy));
            shop.trade_character(&mut c, &mut b, &mut wallet, row.item, 1, false)
                .unwrap();
            assert_eq!(wallet.gil(), 0);
            assert_eq!(b.count(row.item), 1);
            let before = b;
            assert!(!b.equip_slot(slot, Some(row.item), career(Job::Ranger, 74)));
            assert_eq!(b, before);
            assert!(b.equip_slot(slot, Some(row.item), c));
            assert_eq!(row.jobs & 0x1fe, row.registered_jobs() & 0x1fe);
        }
    }
    #[test]
    fn samurai_terminal_stock_requires_payment_ownership_and_earned_level() {
        validate_runtime().unwrap();
        let source = supplier();
        let shop = Shop::new(
            &source,
            gear_extensions::WEAPON_SUPPLIER,
            gear_extensions::offers_for(gear_extensions::WEAPON_SUPPLIER).unwrap(),
        )
        .unwrap();
        for permission in SAMURAI_PERMISSIONS {
            let mut c = career(Job::Samurai, 75);
            let mut b = Bag::default();
            b.enable_loadout(c, Journey::Available).unwrap();
            let row = gear_extensions::definition(permission.item).unwrap();
            let slot = match row.kind {
                gear_extensions::Kind::Melee(_) => crate::loadout::Slot::Main,
                gear_extensions::Kind::Ranged(kind) => kind.slot(),
                _ => unreachable!(),
            };
            assert!(!b.equip_slot(slot, Some(row.item), c));
            let mut wallet = Wallet::default().prepare();
            let before = (c, b, wallet);
            assert!(shop
                .trade_character(&mut c, &mut b, &mut wallet, row.item, 1, false)
                .is_err());
            assert_eq!((c, b, wallet), before);
            assert!(wallet.credit(row.buy));
            shop.trade_character(&mut c, &mut b, &mut wallet, row.item, 1, false)
                .unwrap();
            assert_eq!(wallet.gil(), 0);
            assert_eq!(b.count(row.item), 1);
            let before = b;
            assert!(!b.equip_slot(slot, Some(row.item), career(Job::Samurai, 74)));
            assert_eq!(b, before);
            assert!(b.equip_slot(slot, Some(row.item), c));
            let prior = row.jobs
                | if RANGER_PERMISSIONS.iter().any(|p| p.item == row.item) {
                    RANGER_MASK
                } else {
                    0
                };
            let beastmaster = crate::beastmaster_gear::JOB_MASK;
            assert_eq!(
                row.registered_jobs()
                    & !(SAMURAI_MASK
                        | beastmaster
                        | crate::dragoon_gear::JOB_MASK
                        | crate::summoner_gear::JOB_MASK
                        | crate::puppetmaster_gear::JOB_MASK),
                prior
            );
            assert_eq!(
                row.registered_jobs() & beastmaster != 0,
                matches!(
                    row.item,
                    Item::TerminalDagger
                        | Item::TerminalSword
                        | Item::TerminalClub
                        | Item::TerminalStaff
                        | Item::TerminalReturning
                        | Item::TerminalThrown
                )
            );
        }
    }
}
