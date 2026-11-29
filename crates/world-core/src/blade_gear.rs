//! Authored katana/great-katana items for future job packs. Ordinary Coumuna
//! stock supplies every row; registration never grants items, jobs or skills.
use crate::{
    area_shop::Offer,
    equipment::Weapon,
    inventory::{Bag, Item},
    jobs::Job,
    melee_skills::Skill,
    storage::Storage,
};
use std::sync::OnceLock;
pub const SOURCE: &str = include_str!("../content/campaign/blade-gear.txt");
pub const SUPPLIER: u32 = 17_776_714;
pub const AREA: u16 = 244;
pub const ITEM_BASE: u32 = 40_100;
pub const COUNT: usize = 10;
const LEVELS: [u8; 5] = [1, 15, 30, 50, 70];
const NAMES: [&str; COUNT] = [
    "Initiate Katana",
    "Scout Katana",
    "Adept Katana",
    "Veteran Katana",
    "Master Katana",
    "Initiate Great Katana",
    "Scout Great Katana",
    "Adept Great Katana",
    "Veteran Great Katana",
    "Master Great Katana",
];
struct Row {
    weapon: Weapon,
    family: Skill,
    buy: u32,
}
struct Catalog {
    rows: Vec<Row>,
    weapons: Vec<Weapon>,
}
fn parse(source: &str) -> Result<Catalog, String> {
    let mut lines = source
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    if lines.next() != Some("FFXI_BLADE_GEAR 1")
        || lines.next() != Some("supplier 244 17776714")
        || lines.next()
            != Some("policy five-tiers-per-family no-resale no-hidden-effects no-job-access-grant")
    {
        return Err("Unknown blade gear source/supplier".into());
    }
    let mut rows = Vec::new();
    for (index, line) in lines.enumerate() {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() != 7 || index >= COUNT {
            return Err("Invalid blade gear extent/row".into());
        }
        let number = |i: usize| {
            fields[i]
                .parse::<u32>()
                .map_err(|_| "Invalid blade gear number".to_owned())
        };
        let family = match fields[1] {
            "katana" => Skill::Katana,
            "greatkatana" => Skill::GreatKatana,
            _ => return Err("Unknown blade family".into()),
        };
        let weapon = Weapon {
            item: Item::decode(number(0)?)?,
            level: number(2)?.try_into().map_err(|_| "Blade level overflow")?,
            jobs: u32::from_str_radix(fields[3], 16).map_err(|_| "Blade mask")?,
            damage: number(4)?.try_into().map_err(|_| "Blade damage overflow")?,
            client_delay: number(5)?.try_into().map_err(|_| "Blade delay overflow")?,
        };
        let job = if index < 5 { Job::Ninja } else { Job::Samurai };
        let expected_family = if index < 5 {
            Skill::Katana
        } else {
            Skill::GreatKatana
        };
        let buy = number(6)?;
        if weapon.item as u32 != ITEM_BASE + index as u32
            || family != expected_family
            || weapon.level != LEVELS[index % 5]
            || weapon.jobs != 1 << job as u8
            || !(1..=100).contains(&weapon.damage)
            || weapon.client_delay != if index < 5 { 227 } else { 450 }
            || buy != 10 * u32::from(weapon.level).pow(2) + 100 * u32::from(weapon.damage)
        {
            return Err("Blade metadata differs from authored progression".into());
        }
        rows.push(Row {
            weapon,
            family,
            buy,
        });
    }
    if rows.len() != COUNT {
        return Err("Incomplete blade progression".into());
    }
    let weapons = rows.iter().map(|row| row.weapon).collect();
    Ok(Catalog { rows, weapons })
}
fn catalog() -> Result<&'static Catalog, String> {
    static DATA: OnceLock<Result<Catalog, String>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}
pub fn weapons() -> Result<&'static [Weapon], String> {
    Ok(&catalog()?.weapons)
}
pub fn definition(item: Item) -> Option<&'static Weapon> {
    weapons().ok()?.iter().find(|weapon| weapon.item == item)
}
pub fn family(item: Item) -> Option<Skill> {
    catalog()
        .ok()?
        .rows
        .iter()
        .find(|row| row.weapon.item == item)
        .map(|row| row.family)
}
pub fn label(item: Item) -> Option<&'static str> {
    (item as u32)
        .checked_sub(ITEM_BASE)
        .and_then(|i| NAMES.get(i as usize).copied())
}
pub fn two_handed(item: Item) -> bool {
    family(item) == Some(Skill::GreatKatana)
}
pub fn price(item: Item) -> Option<u32> {
    catalog()
        .ok()?
        .rows
        .iter()
        .find(|row| row.weapon.item == item)
        .map(|row| row.buy)
}
pub fn offers() -> Result<Vec<Offer>, String> {
    Ok(catalog()?
        .rows
        .iter()
        .map(|row| Offer {
            item: row.weapon.item,
            buy: row.buy,
            sell: 0,
        })
        .collect())
}
pub fn owned(bag: Bag, storage: Storage) -> bool {
    bag.weapon.is_some_and(|item| definition(item).is_some())
        || bag
            .stacks
            .iter()
            .chain(storage.slots())
            .any(|stack| stack.item.is_some_and(|item| definition(item).is_some()))
}
pub fn validate_supplier(area: &crate::area::Definition) -> Result<(), String> {
    if area.binding().area_ordinal != AREA
        || !crate::landscapes::VERIFIED
            .iter()
            .any(|landscape| landscape.area == AREA && landscape.scene == area.binding().scene)
        || area
            .actor(SUPPLIER)
            .is_none_or(|actor| actor.role != crate::area::Role::Interactable)
    {
        return Err("Blade supply requires Coumuna in Upper Jeuno".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blade_gear_has_all_tiers_and_only_the_matching_future_job_masks() {
        validate_definition().unwrap();
        for (index, weapon) in weapons().unwrap().iter().enumerate() {
            assert_eq!(weapon.level, LEVELS[index % 5]);
            assert_eq!(
                weapon.jobs,
                1 << if index < 5 {
                    Job::Ninja as u8
                } else {
                    Job::Samurai as u8
                }
            );
            assert_eq!(two_handed(weapon.item), index >= 5);
            assert!(label(weapon.item).unwrap().contains("Katana"));
            assert_eq!(offers().unwrap()[index].sell, 0);
        }
        // Ninja, Samurai and Bard are admitted by their complete packs, not
        // by these foundation grades or stock.
        assert!(crate::job_access::enabled(Job::Ninja));
        assert!(crate::job_access::enabled(Job::Samurai));
        assert!(crate::job_access::enabled(Job::Bard));
        assert!(parse(&SOURCE.replace("00002000", "00000002")).is_err());
        assert!(parse(&SOURCE.replace("227 410", "227 0")).is_err());
    }
    #[test]
    fn blade_gear_source_requires_the_real_supplier_in_its_own_scene() {
        use crate::area::{Actor, Binding, Definition, Role};
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|landscape| landscape.area == AREA)
            .unwrap()
            .scene;
        let binding = Binding {
            scene,
            area_ordinal: AREA,
            entity_slot: 6720 + u32::from(AREA),
            entity_source: 1,
            area_source: 1,
        };
        let actor = Actor {
            id: SUPPLIER,
            source_row: 1,
            name: "Coumuna".into(),
            role: Role::Interactable,
            home: glam::Vec3::ZERO,
            radius: 0.3,
            height: 1.8,
        };
        let source = Definition::new(binding, vec![actor.clone()]).unwrap();
        validate_supplier(&source).unwrap();
        assert!(validate_supplier(
            &Definition::new(
                binding,
                vec![Actor {
                    role: Role::Hostile,
                    ..actor
                }]
            )
            .unwrap()
        )
        .is_err());
        assert!(validate_supplier(
            &Definition::new_with_spawn(binding, vec![], glam::Vec3::ZERO).unwrap()
        )
        .is_err());
        assert!(validate_supplier(
            &Definition::new(
                Binding {
                    scene: scene ^ 1,
                    ..binding
                },
                source.actors().to_vec()
            )
            .unwrap()
        )
        .is_err());
    }
}
