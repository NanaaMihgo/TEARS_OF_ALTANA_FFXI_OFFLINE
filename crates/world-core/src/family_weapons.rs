//! Ordinary owned gear for the five additional native melee families. Stronger
//! late weapons with latent/hidden/resource/trial effects remain excluded.
//! Coumuna stock and prices are authored offline alternatives, without resale.
use crate::{
    area_shop::{Definition, Offer},
    equipment::Weapon,
    inventory::{Bag, Item},
    melee_skills::Skill,
    storage::Storage,
};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/family-weapons.txt");
pub const SUPPLIER: u32 = 17_776_714;
pub const COUNT: usize = 30;

struct Row {
    weapon: Weapon,
    family: Skill,
    key: String,
    buy: u32,
}
struct Catalog {
    rows: Vec<Row>,
    weapons: Vec<Weapon>,
}

fn parse(source: &str) -> Result<Catalog, String> {
    if source.len() > 8192 {
        return Err("Family weapon source exceeds bound".into());
    }
    let mut lines = source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("FFXI_FAMILY_WEAPONS 1") {
        return Err("Unknown family weapon revision".into());
    }
    let mut rows = Vec::<Row>::new();
    for line in lines {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if fields.len() != 8 || rows.len() == COUNT {
            return Err("Unsupported family weapon fields/effects".into());
        }
        let number = |i: usize| {
            fields[i]
                .parse::<u32>()
                .map_err(|_| "Invalid family weapon number")
        };
        let family = match number(6)? {
            4 => Skill::GreatSword,
            5 => Skill::Axe,
            6 => Skill::GreatAxe,
            7 => Skill::Scythe,
            8 => Skill::Polearm,
            _ => return Err("Unsupported weapon family".into()),
        };
        let row = Row {
            weapon: Weapon {
                item: Item::decode(number(0)?)?,
                level: number(2)?.try_into().map_err(|_| "Weapon level overflow")?,
                jobs: u32::from_str_radix(fields[3], 16).map_err(|_| "Weapon jobs")?,
                damage: number(4)?.try_into().map_err(|_| "Weapon DMG overflow")?,
                client_delay: number(5)?.try_into().map_err(|_| "Weapon delay overflow")?,
            },
            family,
            key: fields[1].into(),
            buy: number(7)?,
        };
        let w = row.weapon;
        // Never call equipment::definition/family predicates from this OnceLock.
        let mut frozen = crate::equipment::WEAPONS
            .iter()
            .chain(crate::midgame::WEAPONS.iter())
            .chain([&crate::equipment::ASH_STAFF, &crate::hand_to_hand::CESTI]);
        if !row.key.starts_with("weapon.family.")
            || row.key.len() > 80
            || !row.key.bytes().all(|b| b.is_ascii_lowercase() || b == b'.')
            || !(1..=75).contains(&w.level)
            || w.jobs & 0x7e == 0
            || w.jobs & !0x7ffffe != 0
            || !(1..=150).contains(&w.damage)
            || !(180..=600).contains(&w.client_delay)
            || row.buy != 10 * u32::from(w.level).pow(2) + 100 * u32::from(w.damage)
            || frozen.any(|p| p.item == w.item)
            || crate::progression_weapons::weapons()?
                .iter()
                .any(|p| p.item == w.item)
            || rows
                .iter()
                .any(|p| p.weapon.item == w.item || p.key == row.key)
        {
            return Err("Invalid/overlapping family weapon definition".into());
        }
        rows.push(row);
    }
    if rows.len() != COUNT {
        return Err("Incomplete family weapon catalog".into());
    }
    let weapons = rows.iter().map(|r| r.weapon).collect();
    Ok(Catalog { rows, weapons })
}
fn catalog() -> Result<&'static Catalog, String> {
    static DATA: OnceLock<Result<Catalog, String>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}
pub fn weapons() -> Result<&'static [Weapon], String> {
    Ok(&catalog()?.weapons)
}
pub fn definition(item: Item) -> Option<&'static Weapon> {
    weapons().ok()?.iter().find(|w| w.item == item)
}
pub fn family(item: Item) -> Option<Skill> {
    catalog()
        .ok()?
        .rows
        .iter()
        .find(|r| r.weapon.item == item)
        .map(|r| r.family)
}
pub fn is_two_handed(item: Item) -> bool {
    matches!(
        family(item),
        Some(Skill::GreatSword | Skill::GreatAxe | Skill::Scythe | Skill::Polearm)
    )
}
pub fn owned(bag: Bag, storage: Storage) -> bool {
    bag.weapon.is_some_and(|i| definition(i).is_some())
        || bag
            .stacks
            .iter()
            .chain(storage.slots())
            .any(|s| s.item.is_some_and(|i| definition(i).is_some()))
}
pub fn offers() -> Result<Vec<Offer>, String> {
    Ok(catalog()?
        .rows
        .iter()
        .map(|r| Offer {
            item: r.weapon.item,
            buy: r.buy,
            sell: 0,
        })
        .collect())
}
fn predecessor_offers() -> Result<Vec<Offer>, String> {
    // Direct offer helpers only: progression_gear::validate_sources calls back
    // into this module when family stock is present.
    let mut stock = crate::progression_gear::predecessor_offers(SUPPLIER)?;
    stock.extend(crate::progression_weapons::offers()?);
    stock.sort_unstable_by_key(|o| o.item as u32);
    if stock.len() != 30 || stock.windows(2).any(|w| w[0].item == w[1].item) {
        return Err("Unknown predecessor Coumuna stock".into());
    }
    Ok(stock)
}
pub fn validate_sources(shops: &[&Definition]) -> Result<bool, String> {
    let introduced = offers()?;
    if !shops
        .iter()
        .any(|s| introduced.iter().any(|o| s.offer(o.item).is_some()))
    {
        return Ok(false);
    }
    let suppliers = shops
        .iter()
        .filter(|s| s.actor() == SUPPLIER)
        .collect::<Vec<_>>();
    if suppliers.len() != 1 {
        return Err("Incomplete/conflicting family weapon supplier/stock/prices".into());
    }
    let mut expected = predecessor_offers()?;
    expected.extend(introduced.iter().copied());
    // A later, separately validated pack may extend this exact stock on the same
    // supplier; the frozen family prices and predecessor defs stay exact.
    if suppliers[0]
        .offers()
        .iter()
        .any(|o| crate::endgame_gear::contains(o.item))
    {
        expected.extend(crate::endgame_gear::offers_for(SUPPLIER)?);
    }
    expected.extend(crate::wave_b_supplies::additional_offers(suppliers[0])?);
    expected.sort_unstable_by_key(|o| o.item as u32);
    if suppliers[0].offers() != expected
        || introduced
            .iter()
            .any(|o| shops.iter().filter(|s| s.offer(o.item).is_some()).count() != 1)
    {
        return Err("Incomplete/conflicting family weapon supplier/stock/prices".into());
    }
    Ok(true)
}
pub fn extend_shop(
    area: &crate::area::Definition,
    before: &Definition,
) -> Result<Definition, String> {
    before.validate_area(area)?;
    if before.actor() != SUPPLIER
        || area.binding().area_ordinal != 244
        || before.offers() != predecessor_offers()?
    {
        return Err("Family weapon supplier predecessor differs; preserve original".into());
    }
    let mut stock = before.offers().to_vec();
    stock.extend(offers()?);
    Definition::new(area, SUPPLIER, stock)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn family_weapons_all_five_native_families_have_beginner_and_late_plain_options() {
        let list = weapons().unwrap();
        for (family, count, low, high) in [
            (Skill::GreatSword, 6, 10, 60),
            (Skill::Axe, 6, 1, 62),
            (Skill::GreatAxe, 6, 5, 69),
            (Skill::Scythe, 5, 1, 46),
            (Skill::Polearm, 7, 1, 65),
        ] {
            let matching = list
                .iter()
                .filter(|w| super::family(w.item) == Some(family))
                .collect::<Vec<_>>();
            assert_eq!(matching.len(), count);
            assert_eq!(matching.iter().map(|w| w.level).min(), Some(low));
            assert_eq!(matching.iter().map(|w| w.level).max(), Some(high));
            assert!(matching
                .iter()
                .all(|w| is_two_handed(w.item) == (family != Skill::Axe)));
        }
        assert_eq!(definition(Item::BronzeAxe).unwrap().damage, 8);
        assert_ne!(
            definition(Item::MandibularSickle).unwrap().jobs
                & (1 << crate::jobs::Job::BlackMage as u8),
            0
        );
        assert!(definition(Item::GoldSword).is_none());
        assert!(!is_two_handed(Item::GoldSword));
        assert_eq!(offers().unwrap().len(), COUNT);
        assert!(offers().unwrap().iter().all(|o| o.buy > 0 && o.sell == 0));
        assert!(!owned(Bag::default(), Storage::default()));
        let mut bag = Bag::default();
        assert!(bag.add(Item::BronzeAxe, 1));
        assert!(owned(bag, Storage::default()));
    }
    #[test]
    fn family_weapons_reject_incomplete_duplicate_wrong_family_and_unknown_effects() {
        let line = SOURCE.lines().find(|l| l.starts_with("16640 ")).unwrap();
        for source in [
            SOURCE.replace("FFXI_FAMILY_WEAPONS 1", "FFXI_FAMILY_WEAPONS 2"),
            SOURCE.replace(line, ""),
            format!("{SOURCE}{line}\n"),
            SOURCE.replace(line, &format!("{line} Latent:Attack+10")),
            SOURCE.replace(line, &line.replace(" 5 810", " 29 810")),
            SOURCE.replace(line, &line.replace(" 5 810", " 5 0")),
            SOURCE.replace(line, &line.replace("00400b02", "ffffffff")),
        ] {
            assert!(parse(&source).is_err());
        }
    }
    #[test]
    fn family_weapons_exact_extension_retains_old_thirty_offers_and_rejects_changes() {
        use crate::area::{Actor, Binding, Role};
        let area = crate::area::Definition::new(
            Binding {
                scene: 42,
                area_ordinal: 244,
                entity_slot: 6964,
                entity_source: 91,
                area_source: 92,
            },
            [SUPPLIER, SUPPLIER + 1]
                .into_iter()
                .enumerate()
                .map(|(i, id)| Actor {
                    id,
                    source_row: i as u32 + 1,
                    name: format!("Diagnostic supplier{i}"),
                    home: glam::Vec3::new(i as f32, 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                })
                .collect(),
        )
        .unwrap();
        let before = Definition::new(&area, SUPPLIER, predecessor_offers().unwrap()).unwrap();
        assert!(!validate_sources(&[&before]).unwrap());
        let after = extend_shop(&area, &before).unwrap();
        assert_eq!(after.offers().len(), 60);
        assert!(validate_sources(&[&after]).unwrap());
        for offer in before.offers() {
            assert_eq!(after.offer(offer.item), Some(*offer));
        }
        assert!(extend_shop(&area, &after).is_err());
        let mut old_wrong_price = before.offers().to_vec();
        old_wrong_price[0].buy += 1;
        let old_wrong_price = Definition::new(&area, SUPPLIER, old_wrong_price).unwrap();
        assert!(extend_shop(&area, &old_wrong_price).is_err());
        for index in [0, 30] {
            let mut offers = after.offers().to_vec();
            offers[index].buy += 1;
            let bad = Definition::new(&area, SUPPLIER, offers).unwrap();
            assert!(validate_sources(&[&bad]).is_err());
        }
        let mut partial = after.offers().to_vec();
        partial.retain(|o| o.item != Item::BronzeAxe);
        let partial = Definition::new(&area, SUPPLIER, partial).unwrap();
        assert!(validate_sources(&[&partial]).is_err());
        let mut extra = after.offers().to_vec();
        extra.push(Offer {
            item: Item::CrystalBass,
            buy: 300,
            sell: 0,
        });
        let extra = Definition::new(&area, SUPPLIER, extra).unwrap();
        assert!(validate_sources(&[&extra]).is_err());
        let elsewhere = Definition::new(&area, SUPPLIER + 1, vec![offers().unwrap()[0]]).unwrap();
        assert!(validate_sources(&[&elsewhere]).is_err());
        assert!(validate_sources(&[&after, &elsewhere]).is_err());
        assert!(validate_sources(&[&after, &after]).is_err());
        assert_eq!(Definition::decode(&after.encode(), &area).unwrap(), after);
    }
}
