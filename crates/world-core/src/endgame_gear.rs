//! Authored level 70-75 vendor stock for the six effect/ranged equipment rows
//! (`equipment_mods`). The pack adds stock only: the item identities are the
//! reserved own-item block `40036..40042`, so no retail merchant, price or item
//! name is claimed, and every predecessor offer on both suppliers stays exact.
//! Prices are authored offline selections and nothing here is resold (sell 0).
use crate::{
    area_shop::{Definition, Offer},
    inventory::Item,
};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/endgame-gear.txt");
pub const WEAPON_SUPPLIER: u32 = 17_776_714;
pub const ARMOR_SUPPLIER: u32 = 17_793_038;
pub const SUPPLIERS: [(u32, u16); 2] = [(WEAPON_SUPPLIER, 244), (ARMOR_SUPPLIER, 248)];
pub const COUNT: usize = 6;

/// The exact terminal predecessor size per supplier: the family weapon pack on
/// the weapon vendor and the plain shield pack on the armorer. It is the size a
/// terminal adoption extends from.
const PREDECESSOR_COUNT: [(u32, usize); 2] = [(WEAPON_SUPPLIER, 60), (ARMOR_SUPPLIER, 62)];

/// The authored policy line, verbatim from the source.
pub const POLICY: &str = "policy level70-75 authored-price no-resale real-owned-item-ids";

/// Authored offline prices in item order; the parser cross-checks the source
/// against this table, which is the compile-time expectation, not a formula.
const PRICES: [(Item, u32); COUNT] = [
    (Item::AuthoredHasteGear, 44_000),
    (Item::AuthoredRefreshGear, 42_000),
    (Item::AuthoredRegainGear, 38_000),
    (Item::AuthoredEnmityGear, 36_000),
    (Item::AuthoredRangedAmmo, 1_200),
    (Item::AuthoredRangedWeapon, 96_000),
];

/// One authored stock row: which existing supplier sells which own item, and
/// the authored gil price. `sell` is 0 for every row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub item: Item,
    pub supplier: u32,
    pub buy: u32,
}

/// The supplier that sells a row, taken from the item's existing equipment row:
/// melee/effect armor goes to the armorer, the two ranged rows to the weapon
/// vendor. `None` for an item this pack does not stock.
fn supplier_for(item: Item) -> Option<u32> {
    if crate::equipment_mods::armor_definition(item).is_some() {
        Some(ARMOR_SUPPLIER)
    } else if crate::equipment_mods::ranged_definition(item).is_some() {
        Some(WEAPON_SUPPLIER)
    } else {
        None
    }
}

fn table() -> Result<&'static [Row], String> {
    static DATA: OnceLock<Result<Vec<Row>, String>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE))
        .as_ref()
        .map(Vec::as_slice)
        .map_err(Clone::clone)
}

fn parse(source: &str) -> Result<Vec<Row>, String> {
    if source.len() > 4096 {
        return Err("Endgame gear source exceeds bound".into());
    }
    let mut lines = source
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    if lines.next() != Some("FFXI_ENDGAME_GEAR 1") {
        return Err("Unknown endgame gear revision".into());
    }
    let mut rows = Vec::<Row>::new();
    let mut policy = false;
    let mut suppliers = Vec::<u32>::new();
    for line in lines {
        let f = line.split_whitespace().collect::<Vec<_>>();
        match f.first().copied() {
            Some("policy") => {
                if policy || line != POLICY {
                    return Err("Unknown endgame gear policy".into());
                }
                policy = true;
            }
            Some("supplier") => {
                let (wanted, ordinal) = match f.get(1).copied() {
                    Some("weapons") => (WEAPON_SUPPLIER, 244),
                    Some("armor") => (ARMOR_SUPPLIER, 248),
                    _ => return Err("Unknown endgame gear supplier name".into()),
                };
                if f.len() != 4
                    || suppliers.len() >= SUPPLIERS.len()
                    || SUPPLIERS[suppliers.len()] != (wanted, ordinal)
                    || f[2] != ordinal.to_string()
                    || f[3] != wanted.to_string()
                {
                    return Err("Endgame gear supplier line is out of order or differs".into());
                }
                suppliers.push(wanted);
            }
            Some("stock") => {
                if f.len() != 4 || rows.len() == COUNT || suppliers.len() != SUPPLIERS.len() {
                    return Err("Malformed endgame gear stock row".into());
                }
                let item = Item::decode(f[2].parse().map_err(|_| "Invalid endgame gear item")?)?;
                let buy = f[3]
                    .parse::<u32>()
                    .map_err(|_| "Invalid endgame gear price")?;
                let expected = PRICES[rows.len()];
                let supplier = supplier_for(item).ok_or("Endgame gear item is not an owned row")?;
                if item != expected.0
                    || buy != expected.1
                    || f[1].parse::<u32>().ok() != Some(supplier)
                    || crate::equipment_mods::armor_definition(item).is_some_and(|a| {
                        !(crate::equipment_mods::LEVEL_MIN..=crate::equipment_mods::LEVEL_MAX)
                            .contains(&a.level)
                    })
                {
                    return Err("Unapproved endgame gear stock item/supplier/price".into());
                }
                rows.push(Row {
                    item,
                    supplier,
                    buy,
                });
            }
            _ => return Err("Unknown endgame gear line".into()),
        }
    }
    if !policy || suppliers.len() != SUPPLIERS.len() || rows.len() != COUNT {
        return Err("Incomplete endgame gear policy/suppliers/stock".into());
    }
    Ok(rows)
}

pub fn validate_definition() -> Result<(), String> {
    table().map(|_| ())
}

pub fn rows() -> Result<&'static [Row], String> {
    table()
}

pub fn definition(item: Item) -> Option<&'static Row> {
    rows().ok()?.iter().find(|row| row.item == item)
}

pub fn contains(item: Item) -> bool {
    definition(item).is_some()
}

pub fn offers() -> Result<Vec<Offer>, String> {
    offers_for_rows(rows()?)
}

fn offers_for_rows(rows: &[Row]) -> Result<Vec<Offer>, String> {
    Ok(rows
        .iter()
        .map(|row| Offer {
            item: row.item,
            buy: row.buy,
            sell: 0,
        })
        .collect())
}

pub fn offers_for(actor: u32) -> Result<Vec<Offer>, String> {
    if !SUPPLIERS.iter().any(|(supplier, _)| *supplier == actor) {
        return Err("Unknown endgame equipment supplier".into());
    }
    let rows = rows()?
        .iter()
        .filter(|row| row.supplier == actor)
        .copied()
        .collect::<Vec<_>>();
    if rows.is_empty() {
        return Err("Endgame gear supplier has no stock".into());
    }
    offers_for_rows(&rows)
}

/// The exact stock this pack extends: the frozen predecessor offers plus the
/// leveling pack and the additive packs that shipped before this one, with no
/// endgame offer. It is the BEFORE state a level 70-75 save adopts from.
pub fn predecessor_stock(actor: u32) -> Result<Vec<Offer>, String> {
    let mut stock = crate::progression_gear::predecessor_offers(actor)?;
    stock.extend(crate::progression_gear::leveling_offers(actor)?);
    match actor {
        WEAPON_SUPPLIER => stock.extend(crate::family_weapons::offers()?),
        ARMOR_SUPPLIER => stock.extend(crate::shield_gear::offers()?),
        _ => return Err("Unknown endgame equipment supplier".into()),
    }
    stock.sort_unstable_by_key(|offer| offer.item as u32);
    let expected = PREDECESSOR_COUNT
        .iter()
        .find(|(supplier, _)| *supplier == actor)
        .map(|(_, count)| *count)
        .ok_or("Unknown endgame equipment supplier")?;
    if stock.len() != expected {
        return Err("Unknown endgame predecessor stock".into());
    }
    if stock.windows(2).any(|w| w[0].item == w[1].item) {
        return Err("Duplicate endgame predecessor offer".into());
    }
    Ok(stock)
}

/// Produce the version-22 terminal shop only from the exact family/defense
/// predecessor stock. It appends the six authored offers and nothing else; a
/// fresh bake never places this stock in an earlier stage.
pub fn extend_shop(
    area: &crate::area::Definition,
    before: &Definition,
) -> Result<Definition, String> {
    before.validate_area(area)?;
    let ordinal = SUPPLIERS
        .iter()
        .find(|(supplier, _)| *supplier == before.actor())
        .ok_or("Unknown endgame equipment supplier")?
        .1;
    if area.binding().area_ordinal != ordinal
        || before.offers() != predecessor_stock(before.actor())?
    {
        return Err("Endgame supplier predecessor differs; preserve original".into());
    }
    let mut stock = before.offers().to_vec();
    stock.extend(offers_for(before.actor())?);
    Definition::new(area, before.actor(), stock)
}

/// False only when neither supplier carries any endgame offer. A partial pack
/// (one supplier, a missing offer, a repriced offer) fails.
pub fn validate_sources(shops: &[&Definition]) -> Result<bool, String> {
    validate_definition()?;
    let introduced = offers()?;
    if !shops.iter().any(|shop| {
        introduced
            .iter()
            .any(|offer| shop.offer(offer.item).is_some())
    }) {
        return Ok(false);
    }
    for (actor, _) in SUPPLIERS {
        let suppliers = shops
            .iter()
            .filter(|shop| shop.actor() == actor)
            .collect::<Vec<_>>();
        let stock = offers_for(actor)?;
        if suppliers.len() != 1
            || stock
                .iter()
                .any(|offer| suppliers[0].offer(offer.item) != Some(*offer))
            || suppliers[0]
                .offers()
                .iter()
                .filter(|offer| contains(offer.item))
                .count()
                != stock.len()
        {
            return Err("Incomplete/conflicting endgame supplier stock or prices".into());
        }
    }
    if introduced.iter().any(|offer| {
        shops
            .iter()
            .filter(|s| s.offer(offer.item).is_some())
            .count()
            != 1
    }) {
        return Err("Endgame stock is offered by more or fewer than one shop".into());
    }
    crate::wave_b_supplies::validate_sources(shops)?;
    // The rest of both stocks must stay exactly the additive leveling state the
    // progression pack already validates, so this pack adds stock and nothing else.
    if !crate::progression_gear::validate_sources(shops)? {
        return Err("Endgame stock requires the complete predecessor equipment stock".into());
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endgame_gear_six_owned_items_are_authored_stock_on_the_two_vendors() {
        validate_definition().unwrap();
        assert_eq!(rows().unwrap().len(), COUNT);
        let armor = offers_for(ARMOR_SUPPLIER).unwrap();
        let weapons = offers_for(WEAPON_SUPPLIER).unwrap();
        assert_eq!((armor.len(), weapons.len()), (4, 2));
        assert_eq!(
            armor
                .iter()
                .map(|o| (o.item as u32, o.buy))
                .collect::<Vec<_>>(),
            [
                (40_036, 44_000),
                (40_037, 42_000),
                (40_038, 38_000),
                (40_039, 36_000)
            ]
        );
        assert_eq!(
            weapons
                .iter()
                .map(|o| (o.item as u32, o.buy))
                .collect::<Vec<_>>(),
            [(40_040, 1_200), (40_041, 96_000)]
        );
        for offer in armor.iter().chain(weapons.iter()) {
            assert_eq!(offer.sell, 0);
            assert!(offer.buy > 0);
            assert_eq!(definition(offer.item).unwrap().buy, offer.buy);
            assert!(crate::equipment_mods::describe(offer.item).is_some());
        }
        assert!(!contains(Item::BrassCap));
        assert_eq!(definition(Item::BrassCap), None);
        assert_eq!(
            offers_for(17_776_715).unwrap_err().as_str(),
            "Unknown endgame equipment supplier"
        );
        assert_eq!(predecessor_stock(WEAPON_SUPPLIER).unwrap().len(), 60);
        assert_eq!(predecessor_stock(ARMOR_SUPPLIER).unwrap().len(), 62);
        for (actor, _) in SUPPLIERS {
            assert!(!predecessor_stock(actor)
                .unwrap()
                .iter()
                .any(|offer| contains(offer.item)));
        }
    }

    #[test]
    fn endgame_gear_is_the_terminal_stage_of_the_progression_family_defense_chain() {
        use crate::area::{Actor, Binding, Role};
        let areas = SUPPLIERS.map(|(actor, ordinal)| {
            crate::area::Definition::new(
                Binding {
                    scene: u64::from(ordinal),
                    area_ordinal: ordinal,
                    entity_slot: 6966,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: actor,
                    source_row: 1,
                    name: "Chain supplier fixture".into(),
                    home: glam::Vec3::ZERO,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
            )
            .unwrap()
        });
        let version =
            |shop: &Definition| u32::from_le_bytes(shop.encode()[8..12].try_into().unwrap());
        let melee = (0..2)
            .map(|i| {
                Definition::new(
                    &areas[i],
                    SUPPLIERS[i].0,
                    crate::progression_gear::predecessor_offers(SUPPLIERS[i].0).unwrap(),
                )
                .unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!((melee[0].offers().len(), melee[1].offers().len()), (10, 1));
        // The progression stage appends only its leveling offers.
        let progression = (0..2)
            .map(|i| crate::progression_gear::extend_shop(&areas[i], &melee[i]).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            (progression[0].offers().len(), progression[1].offers().len()),
            (30, 53)
        );
        assert_eq!(version(&progression[0]), 18);
        assert!(!progression
            .iter()
            .any(|shop| shop.offers().iter().any(|offer| contains(offer.item))));
        // Families extend the weapon vendor and defenses extend the armorer; each
        // stage demands exactly the predecessor its predecessor produced.
        let families = crate::family_weapons::extend_shop(&areas[0], &progression[0]).unwrap();
        let defenses = crate::shield_gear::extend_shop(&areas[1], &progression[1]).unwrap();
        assert_eq!((version(&families), version(&defenses)), (19, 20));
        assert_eq!((families.offers().len(), defenses.offers().len()), (60, 62));
        assert_eq!(
            families.offers(),
            predecessor_stock(WEAPON_SUPPLIER).unwrap().as_slice()
        );
        assert_eq!(
            defenses.offers(),
            predecessor_stock(ARMOR_SUPPLIER).unwrap().as_slice()
        );
        // The endgame pack is terminal: 60 -> 62 weapons and 62 -> 66 armor.
        let weapon = extend_shop(&areas[0], &families).unwrap();
        let armor = extend_shop(&areas[1], &defenses).unwrap();
        assert_eq!((families.offers().len(), weapon.offers().len()), (60, 62));
        assert_eq!(defenses.offers().len(), 62);
        assert_eq!(armor.offers().len(), 66);
        assert_eq!((version(&weapon), version(&armor)), (22, 22));
        for (actor, before, after) in [
            (WEAPON_SUPPLIER, &families, &weapon),
            (ARMOR_SUPPLIER, &defenses, &armor),
        ] {
            for offer in before.offers() {
                assert_eq!(after.offer(offer.item), Some(*offer));
            }
            assert_eq!(
                after
                    .offers()
                    .iter()
                    .filter(|offer| contains(offer.item))
                    .count(),
                offers_for(actor).unwrap().len()
            );
            assert_eq!(
                crate::area_shop::Binding::new(before)
                    .extend(before, after)
                    .unwrap(),
                crate::area_shop::Binding::new(after)
            );
        }
        let sources = [&weapon, &armor];
        assert!(validate_sources(&sources).unwrap());
        assert!(crate::progression_gear::validate_sources(&sources).unwrap());
        // A non-terminal predecessor (melee or leveling) and the other supplier's
        // area are refused instead of silently extended.
        assert!(extend_shop(&areas[0], &melee[0]).is_err());
        assert!(extend_shop(&areas[1], &melee[1]).is_err());
        assert!(extend_shop(&areas[0], &progression[0]).is_err());
        assert!(extend_shop(&areas[1], &progression[1]).is_err());
        assert!(extend_shop(&areas[0], &defenses).is_err());
        assert!(extend_shop(&areas[1], &families).is_err());
        // Partial, repriced and already-extended predecessor offers are refused.
        let mut partial = predecessor_stock(WEAPON_SUPPLIER).unwrap();
        partial.pop();
        let partial = Definition::new(&areas[0], WEAPON_SUPPLIER, partial).unwrap();
        assert!(extend_shop(&areas[0], &partial).is_err());
        let mut repriced = predecessor_stock(ARMOR_SUPPLIER).unwrap();
        repriced[0].buy += 1;
        let repriced = Definition::new(&areas[1], ARMOR_SUPPLIER, repriced).unwrap();
        assert!(extend_shop(&areas[1], &repriced).is_err());
        let mut extended = predecessor_stock(ARMOR_SUPPLIER).unwrap();
        extended.extend(offers_for(ARMOR_SUPPLIER).unwrap());
        let extended = Definition::new(&areas[1], ARMOR_SUPPLIER, extended).unwrap();
        assert!(extend_shop(&areas[1], &extended).is_err());
        // A duplicated offer never reaches `extend_shop`: the shop format refuses it.
        let mut duplicate = predecessor_stock(WEAPON_SUPPLIER).unwrap();
        duplicate.push(duplicate[0]);
        assert!(Definition::new(&areas[0], WEAPON_SUPPLIER, duplicate).is_err());
    }

    #[test]
    fn endgame_gear_rejects_repriced_partial_wrong_supplier_and_unknown_rows() {
        let haste = SOURCE
            .lines()
            .find(|line| line.starts_with("stock 17793038 40036 "))
            .unwrap();
        for source in [
            SOURCE.replace("FFXI_ENDGAME_GEAR 1", "FFXI_ENDGAME_GEAR 2"),
            SOURCE.replace(haste, ""),
            format!("{SOURCE}{haste}\n"),
            SOURCE.replace(haste, &haste.replace("44000", "43999")),
            SOURCE.replace(haste, &haste.replace("17793038", "17776714")),
            SOURCE.replace(haste, &haste.replace("40036", "40035")),
            SOURCE.replace(haste, &haste.replace("40036", "16392")),
            SOURCE.replace(
                "policy level70-75 authored-price no-resale real-owned-item-ids",
                "policy level70-75 authored-price resale real-owned-item-ids",
            ),
            SOURCE.replace("supplier armor 248 17793038", "supplier armor 248 17793039"),
            SOURCE.replace("supplier weapons 244 17776714\n", ""),
        ] {
            assert!(parse(&source).is_err(), "accepted: {source}");
        }
        let rows = SOURCE
            .lines()
            .filter(|line| line.starts_with("stock "))
            .collect::<Vec<_>>();
        let reordered = SOURCE
            .replace(rows[0], "")
            .replace(rows[1], rows[0])
            .replace(
                "stock 17776714 40040 1200",
                &format!("{}\nstock 17776714 40040 1200", rows[1]),
            );
        assert!(parse(&reordered).is_err());
    }

    #[test]
    fn endgame_stock_extends_both_exact_predecessor_shops_and_refuses_partial() {
        use crate::area::{Actor, Binding, Role};
        use crate::area_shop::Offer;
        let areas = SUPPLIERS.map(|(actor, ordinal)| {
            crate::area::Definition::new_with_spawn(
                Binding {
                    scene: u64::from(ordinal),
                    area_ordinal: ordinal,
                    entity_slot: 6964,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: actor,
                    source_row: 1,
                    name: "Endgame supplier fixture".into(),
                    home: glam::Vec3::ZERO,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
                glam::Vec3::ZERO,
            )
            .unwrap()
        });
        let before = (0..2)
            .map(|i| {
                Definition::new(
                    &areas[i],
                    SUPPLIERS[i].0,
                    predecessor_stock(SUPPLIERS[i].0).unwrap(),
                )
                .unwrap()
            })
            .collect::<Vec<_>>();
        let after = (0..2)
            .map(|i| {
                let mut stock = before[i].offers().to_vec();
                stock.extend(offers_for(SUPPLIERS[i].0).unwrap());
                Definition::new(&areas[i], SUPPLIERS[i].0, stock).unwrap()
            })
            .collect::<Vec<_>>();
        let refs = before.iter().collect::<Vec<_>>();
        assert!(!validate_sources(&refs).unwrap());
        let refs = after.iter().collect::<Vec<_>>();
        assert!(validate_sources(&refs).unwrap());
        assert_eq!(after[0].offers().len(), 62);
        assert_eq!(after[1].offers().len(), 66);
        assert_eq!(
            Definition::decode(&after[1].encode(), &areas[1]).unwrap(),
            after[1]
        );
        assert_eq!(
            u32::from_le_bytes(after[1].encode()[8..12].try_into().unwrap()),
            22
        );
        for (old, new) in before.iter().zip(&after) {
            for offer in old.offers() {
                assert_eq!(new.offer(offer.item), Some(*offer));
            }
            assert_eq!(
                crate::area_shop::Binding::new(old)
                    .extend(old, new)
                    .unwrap(),
                crate::area_shop::Binding::new(new)
            );
        }
        // one supplier only, a lost offer, a repriced offer, and an extra copy
        assert!(validate_sources(&[&after[0]]).is_err());
        let mut partial = after[1].offers().to_vec();
        partial.retain(|offer| offer.item != Item::AuthoredHasteGear);
        assert!(validate_sources(&[
            &after[0],
            &Definition::new(&areas[1], SUPPLIERS[1].0, partial).unwrap()
        ])
        .is_err());
        for item in [Item::AuthoredHasteGear, Item::AuthoredEnmityGear] {
            let mut changed = after[1].offers().to_vec();
            changed.iter_mut().find(|o| o.item == item).unwrap().buy += 1;
            assert!(validate_sources(&[
                &after[0],
                &Definition::new(&areas[1], SUPPLIERS[1].0, changed).unwrap()
            ])
            .is_err());
        }
        let mut extra = after[1].offers().to_vec();
        extra.push(Offer {
            item: Item::AuthoredHasteGear,
            buy: 44_000,
            sell: 0,
        });
        assert!(Definition::new(&areas[1], SUPPLIERS[1].0, extra).is_err());
        let elsewhere = Definition::new(
            &crate::area::Definition::new_with_spawn(
                Binding {
                    scene: 43,
                    area_ordinal: 232,
                    entity_slot: 6964,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: SUPPLIERS[1].0,
                    source_row: 1,
                    name: "Elsewhere".into(),
                    home: glam::Vec3::ZERO,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
                glam::Vec3::ZERO,
            )
            .unwrap(),
            SUPPLIERS[1].0,
            offers_for(SUPPLIERS[1].0).unwrap(),
        )
        .unwrap();
        assert!(validate_sources(&[&after[0], &elsewhere]).is_err());
    }
}
