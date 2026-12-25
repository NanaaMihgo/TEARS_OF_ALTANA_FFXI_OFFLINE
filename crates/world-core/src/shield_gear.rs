//! Additive plain owned shields. Types are observed item metadata; defensive
//! rates belong to the separately adopted defense policy. Lauan remains frozen.
use crate::{
    area_shop::{Definition, Offer},
    inventory::{Bag, Item},
    loadout::Armor,
    storage::Storage,
};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/shield-gear.txt");
pub const SUPPLIER: u32 = 17_793_038;
pub const COUNT: usize = 9;
// Approved bounded bilingual audit: ID, level, jobs, DEF, observed type.
const OWNED: [(u32, u8, u32, u16, u8); COUNT] = [
    (12290, 8, 0x12ea, 2, 2),
    (12291, 13, 0x12ea, 3, 2),
    (12292, 20, 0x12ea, 4, 2),
    (12293, 36, 0x12ea, 6, 2),
    (12294, 48, 0x12ea, 8, 2),
    (12299, 9, 0x12a2, 3, 1),
    (12300, 31, 0x12a2, 7, 1),
    (12301, 45, 0x12a2, 10, 1),
    (12311, 55, 0x12ea, 11, 2),
];
struct Catalog {
    armor: Vec<Armor>,
    kinds: Vec<u8>,
}
fn parse(source: &str) -> Result<Catalog, String> {
    if source.len() > 4096 {
        return Err("Shield source exceeds bound".into());
    }
    let mut lines = source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("FFXI_SHIELD_GEAR 1") {
        return Err("Unknown shield gear revision".into());
    }
    let mut armor = Vec::<Armor>::new();
    let mut kinds = Vec::new();
    for line in lines {
        let f = line.split_whitespace().collect::<Vec<_>>();
        if f.len() != 8 || armor.len() == COUNT {
            return Err("Unsupported shield fields/effects".into());
        }
        let n = |i: usize| f[i].parse::<u32>().map_err(|_| "Invalid shield number");
        let a = Armor {
            item: Item::decode(n(0)?)?,
            revision: 1,
            key: f[1].into(),
            level: n(2)?.try_into().map_err(|_| "Shield level overflow")?,
            slots: u16::from_str_radix(f[3], 16).map_err(|_| "Shield slots")?,
            jobs: u32::from_str_radix(f[4], 16).map_err(|_| "Shield jobs")?,
            defense: n(5)?.try_into().map_err(|_| "Shield DEF overflow")?,
            modifiers: [0; 7],
            buy: n(7)?,
            sell: 0,
        };
        let kind = n(6)?.try_into().map_err(|_| "Shield type overflow")?;
        // Direct predecessor catalogs only; loadout::definition/all_armor call
        // back into this OnceLock through the additive equipment lookup.
        if !OWNED.contains(&(a.item as u32, a.level, a.jobs, a.defense, kind))
            || a.slots != 2
            || !a.key.starts_with("gear.shield.")
            || a.key.len() > 80
            || !a.key.bytes().all(|b| b.is_ascii_lowercase() || b == b'.')
            || a.buy != 2 * u32::from(a.level).pow(2) + 25 * u32::from(a.defense)
            || armor.iter().any(|p| p.item == a.item || p.key == a.key)
            || crate::loadout::catalog()?.iter().any(|p| p.item == a.item)
            || crate::stat_gear::catalog()?
                .iter()
                .any(|p| p.item == a.item)
            || crate::progression_armor::catalog()?
                .iter()
                .any(|p| p.item == a.item)
        {
            return Err("Unapproved/conflicting plain shield definition".into());
        }
        armor.push(a);
        kinds.push(kind);
    }
    if armor.len() != COUNT {
        return Err("Incomplete shield gear catalog".into());
    }
    Ok(Catalog { armor, kinds })
}
fn catalog() -> Result<&'static Catalog, String> {
    static DATA: OnceLock<Result<Catalog, String>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}
pub fn armor() -> Result<&'static [Armor], String> {
    Ok(&catalog()?.armor)
}
pub fn definition(item: Item) -> Option<&'static Armor> {
    armor().ok()?.iter().find(|a| a.item == item).or_else(|| {
        crate::gear_extensions::armor_definition(item)
            .filter(|_| crate::gear_extensions::shield_kind(item).is_some())
    })
}
pub fn kind(item: Item) -> Option<u8> {
    if item == Item::LauanShield {
        return Some(2);
    }
    if let Some(kind) = crate::gear_extensions::shield_kind(item) {
        return Some(kind);
    }
    if let Some(kind) = crate::drop_gear::shield(item) {
        return Some(kind);
    }
    let data = catalog().ok()?;
    data.armor
        .iter()
        .position(|a| a.item == item)
        .map(|i| data.kinds[i])
}
/// New shields only: the frozen Lauan is legal in predecessor contexts.
pub fn owned(bag: Bag, storage: Storage) -> bool {
    bag.stacks
        .iter()
        .chain(storage.slots())
        .any(|s| s.item.is_some_and(|i| definition(i).is_some()))
}
pub fn offers() -> Result<Vec<Offer>, String> {
    Ok(armor()?
        .iter()
        .map(|a| Offer {
            item: a.item,
            buy: a.buy,
            sell: 0,
        })
        .collect())
}
fn predecessor_offers() -> Result<Vec<Offer>, String> {
    // progression_gear::validate_sources calls this module for the later stock;
    // never call that validator here and create a dependency cycle.
    let mut stock = crate::progression_gear::predecessor_offers(SUPPLIER)?;
    stock.extend(crate::progression_armor::offers()?);
    stock.sort_unstable_by_key(|o| o.item as u32);
    if stock.len() != 53 || stock.windows(2).any(|w| w[0].item == w[1].item) {
        return Err("Unknown predecessor Graegham stock".into());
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
        return Err("Incomplete/conflicting shield supplier/stock/prices".into());
    }
    let mut expected = predecessor_offers()?;
    expected.extend(introduced.iter().copied());
    // A later, separately validated pack may extend this exact stock on the same
    // supplier; the frozen shield prices and predecessor defs stay exact.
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
        return Err("Incomplete/conflicting shield supplier/stock/prices".into());
    }
    Ok(true)
}
pub fn extend_shop(
    area: &crate::area::Definition,
    before: &Definition,
) -> Result<Definition, String> {
    before.validate_area(area)?;
    if before.actor() != SUPPLIER
        || area.binding().area_ordinal != 248
        || before.offers() != predecessor_offers()?
    {
        return Err("Shield supplier predecessor differs; preserve original".into());
    }
    let mut stock = before.offers().to_vec();
    stock.extend(offers()?);
    Definition::new(area, SUPPLIER, stock)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shield_gear_nine_plain_choices_keep_lauan_and_type_job_boundaries() {
        assert_eq!(armor().unwrap().len(), 9);
        assert_eq!(kind(Item::LauanShield), Some(2));
        assert!(definition(Item::LauanShield).is_none());
        let old = crate::loadout::catalog()
            .unwrap()
            .iter()
            .find(|a| a.item == Item::LauanShield)
            .unwrap();
        assert_eq!((old.level, old.defense, old.buy, old.sell), (1, 1, 50, 6));
        for a in armor().unwrap() {
            assert_eq!(a.slots, 2);
            assert_eq!(a.modifiers, [0; 7]);
            assert_eq!(a.sell, 0);
            assert_eq!(
                a.jobs,
                if kind(a.item) == Some(1) {
                    0x12a2
                } else {
                    0x12ea
                }
            );
        }
        assert_eq!(definition(Item::Hoplon).unwrap().defense, 11);
        assert_eq!(kind(Item::Aspis), Some(1));
        assert_eq!(kind(Item::BronzeCap), None);
        let mut bag = Bag::default();
        assert!(!owned(bag, Storage::default()));
        assert!(bag.add(Item::LauanShield, 1));
        assert!(!owned(bag, Storage::default()));
        assert!(bag.add(Item::Aspis, 1));
        assert!(owned(bag, Storage::default()));
    }
    #[test]
    fn shield_gear_rejects_incomplete_repriced_wrong_type_jobs_and_effects() {
        let row = SOURCE.lines().find(|l| l.starts_with("12290 ")).unwrap();
        for source in [
            SOURCE.replace("FFXI_SHIELD_GEAR 1", "FFXI_SHIELD_GEAR 2"),
            SOURCE.replace(row, ""),
            format!("{SOURCE}{row}\n"),
            SOURCE.replace(row, &format!("{row} Attack+3")),
            SOURCE.replace(row, &row.replace("2 2 178", "2 3 178")),
            SOURCE.replace(row, &row.replace("178", "179")),
            SOURCE.replace(row, &row.replace("000012ea", "00000182")),
        ] {
            assert!(parse(&source).is_err());
        }
    }
    #[test]
    fn shield_gear_exact_graegham_extension_preserves_all_fifty_three_prices() {
        use crate::area::{Actor, Binding, Role};
        let area = crate::area::Definition::new(
            Binding {
                scene: 42,
                area_ordinal: 248,
                entity_slot: 1,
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
        assert_eq!(after.offers().len(), 62);
        assert!(validate_sources(&[&after]).unwrap());
        assert_eq!(Definition::decode(&after.encode(), &area).unwrap(), after);
        for offer in before.offers() {
            assert_eq!(after.offer(offer.item), Some(*offer));
        }
        assert!(extend_shop(&area, &after).is_err());
        let mut changed = before.offers().to_vec();
        changed[0].buy += 1;
        assert!(extend_shop(&area, &Definition::new(&area, SUPPLIER, changed).unwrap()).is_err());
        for item in [Item::CrystalBass, Item::MapleShield] {
            let mut changed = after.offers().to_vec();
            changed.iter_mut().find(|o| o.item == item).unwrap().buy += 1;
            assert!(
                validate_sources(&[&Definition::new(&area, SUPPLIER, changed).unwrap()]).is_err()
            );
        }
        let mut partial = after.offers().to_vec();
        partial.retain(|o| o.item != Item::Hoplon);
        assert!(validate_sources(&[&Definition::new(&area, SUPPLIER, partial).unwrap()]).is_err());
        let mut extra = after.offers().to_vec();
        extra.push(Offer {
            item: Item::LauanShield,
            buy: 50,
            sell: 6,
        });
        assert!(validate_sources(&[&Definition::new(&area, SUPPLIER, extra).unwrap()]).is_err());
        let elsewhere = Definition::new(&area, SUPPLIER + 1, vec![offers().unwrap()[0]]).unwrap();
        assert!(validate_sources(&[&elsewhere]).is_err());
        assert!(validate_sources(&[&after, &elsewhere]).is_err());
        assert!(validate_sources(&[&after, &after]).is_err());
    }
}
