//! Additive ordinary leveling equipment. No item, skill, level or resource grants.
//! Existing saved equipment/attribute/melee identities remain frozen. This
//! stage appends only the leveling offers; the later additive packs extend it in
//! order (`family_weapons`, `shield_gear`, then the terminal `endgame_gear`), and
//! every predecessor offer and price stays exact.
use crate::{
    area_shop::{Definition, Offer},
    inventory::{Bag, Item},
    jobs::Career,
    storage::Storage,
};
pub const SOURCE: &str = include_str!("../content/campaign/progression-gear.txt");
pub const WEAPON_SUPPLIER: u32 = 17776714;
pub const ARMOR_SUPPLIER: u32 = 17793038;
pub const SUPPLIERS: [(u32, u16); 2] = [(WEAPON_SUPPLIER, 244), (ARMOR_SUPPLIER, 248)];

/// This stage's additive stock: the leveling pack alone. The later packs extend
/// it in order, so a fresh bake never demands its own successor's stock.
pub fn offers_for(actor: u32) -> Result<Vec<Offer>, String> {
    leveling_offers(actor)
}
/// The leveling pack alone: the stock every additive later pack extends.
pub fn leveling_offers(actor: u32) -> Result<Vec<Offer>, String> {
    match actor {
        WEAPON_SUPPLIER => crate::progression_weapons::offers(),
        ARMOR_SUPPLIER => crate::progression_armor::offers(),
        _ => Err("Unknown progression equipment supplier".into()),
    }
}
pub fn predecessor_offers(actor: u32) -> Result<Vec<Offer>, String> {
    if !SUPPLIERS.iter().any(|(a, _)| *a == actor) {
        return Err("Unknown progression equipment supplier".into());
    }
    let mut out = Vec::new();
    for row in SOURCE.lines().filter(|r| r.starts_with("stock ")) {
        let f = row.split_whitespace().collect::<Vec<_>>();
        if f.len() != 5 {
            return Err("Invalid progression stock row".into());
        }
        let n = |i: usize| {
            f[i].parse::<u32>()
                .map_err(|_| "Invalid progression stock number")
        };
        if n(1)? == actor {
            out.push(Offer {
                item: Item::decode(n(2)?)?,
                buy: n(3)?,
                sell: n(4)?,
            });
        }
    }
    if out.len() != if actor == WEAPON_SUPPLIER { 10 } else { 1 } {
        return Err("Incomplete predecessor progression stock".into());
    }
    out.sort_unstable_by_key(|o| o.item as u32);
    Ok(out)
}
/// False only when no introduced equipment occurs anywhere. Partial packs fail.
pub fn validate_sources(shops: &[&Definition]) -> Result<bool, String> {
    validate_definition()?;
    if !shops
        .iter()
        .any(|s| s.offers().iter().any(|o| contains(o.item)))
    {
        return Ok(false);
    }
    // The authored level 70-75 pack is a terminal additive stage on the same two
    // suppliers and is required as a complete pair only when either shop already
    // carries it.
    let endgame = shops.iter().any(|s| {
        s.offers()
            .iter()
            .any(|o| crate::endgame_gear::contains(o.item))
    });
    for (actor, _) in SUPPLIERS {
        let suppliers = shops
            .iter()
            .filter(|s| s.actor() == actor)
            .collect::<Vec<_>>();
        if suppliers.len() != 1 {
            return Err("Missing/duplicate progression equipment supplier".into());
        }
        let introduced = leveling_offers(actor)?;
        let mut expected = predecessor_offers(actor)?;
        expected.extend(introduced.iter().copied());
        // A later, separately validated family pack may extend this exact stock.
        // The frozen progression table/hash and all predecessor prices stay fixed.
        if actor == WEAPON_SUPPLIER
            && suppliers[0]
                .offers()
                .iter()
                .any(|o| crate::family_weapons::definition(o.item).is_some())
        {
            expected.extend(crate::family_weapons::offers()?);
        }
        if actor == ARMOR_SUPPLIER
            && suppliers[0]
                .offers()
                .iter()
                .any(|o| crate::shield_gear::definition(o.item).is_some())
        {
            expected.extend(crate::shield_gear::offers()?);
        }
        let endgame_offers = if endgame {
            crate::endgame_gear::offers_for(actor)?
        } else {
            Vec::new()
        };
        expected.extend(endgame_offers.iter().copied());
        expected.extend(crate::wave_b_supplies::additional_offers(suppliers[0])?);
        expected.sort_unstable_by_key(|o| o.item as u32);
        if suppliers[0].offers() != expected
            || introduced
                .iter()
                .chain(endgame_offers.iter())
                .any(|o| shops.iter().filter(|s| s.offer(o.item).is_some()).count() != 1)
        {
            return Err("Incomplete/conflicting progression equipment stock or prices".into());
        }
    }
    Ok(true)
}
pub fn validate_populations(
    areas: &[crate::area::Definition],
    shops: &[&Definition],
) -> Result<(), String> {
    for (actor, ordinal) in SUPPLIERS {
        let matches = areas
            .iter()
            .filter(|a| a.actor(actor).is_some())
            .collect::<Vec<_>>();
        if matches.len() != 1
            || matches[0].binding().area_ordinal != ordinal
            || matches[0]
                .actor(actor)
                .is_none_or(|a| a.role != crate::area::Role::Interactable)
            || shops
                .iter()
                .filter(|s| s.actor() == actor && s.population() == matches[0].identity())
                .count()
                != 1
        {
            return Err("Progression equipment supplier population missing/conflicting".into());
        }
    }
    Ok(())
}
/// Produce a new sidecar only from the exact unchanged predecessor stock.
pub fn extend_shop(
    area: &crate::area::Definition,
    before: &Definition,
) -> Result<Definition, String> {
    before.validate_area(area)?;
    let ordinal = SUPPLIERS
        .iter()
        .find(|(a, _)| *a == before.actor())
        .ok_or("Unknown progression supplier")?
        .1;
    if area.binding().area_ordinal != ordinal
        || before.offers() != predecessor_offers(before.actor())?
    {
        return Err("Progression shop predecessor differs; preserve original".into());
    }
    let mut offers = before.offers().to_vec();
    offers.extend(offers_for(before.actor())?);
    Definition::new(area, before.actor(), offers)
}

pub fn contains(item: Item) -> bool {
    crate::progression_weapons::definition(item).is_some()
        || crate::progression_armor::definition(item).is_some()
        || crate::endgame_gear::contains(item)
}
pub fn owned(bag: Bag, storage: Storage) -> bool {
    bag.stacks
        .iter()
        .chain(storage.slots())
        .any(|s| s.item.is_some_and(contains))
}
pub fn validate_definition() -> Result<(), String> {
    crate::progression_weapons::weapons()?;
    crate::progression_armor::catalog()?;
    crate::endgame_gear::validate_definition()?;
    if SOURCE
        .lines()
        .filter(|r| r.starts_with("supplier "))
        .collect::<Vec<_>>()
        != [
            "supplier weapons 244 17776714",
            "supplier armor 248 17793038",
        ]
    {
        return Err("Unknown progression supplier policy".into());
    }
    for (actor, _) in SUPPLIERS {
        let mut offers = predecessor_offers(actor)?;
        offers.extend(offers_for(actor)?);
        offers.sort_unstable_by_key(|o| o.item as u32);
        if offers.len() > crate::area_shop::MAX_OFFERS
            || offers.windows(2).any(|w| w[0].item == w[1].item)
        {
            return Err("Progression supplier capacity/duplicate items".into());
        }
    }
    Ok(())
}
pub fn validate_character(
    career: Career,
    bag: Bag,
    storage: Storage,
    physical: bool,
    attributes: bool,
) -> Result<(), String> {
    validate_definition()?;
    if owned(bag, storage)
        && (!physical
            || !attributes
            || !bag.loadout.enabled()
            || !crate::campaign::nation_play(career.campaign()))
    {
        return Err(
            "Progression equipment requires adopted melee/attributes/equipment; preserve save"
                .into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::{Actor, Binding, Role};
    fn area(actor: u32, ordinal: u16) -> crate::area::Definition {
        crate::area::Definition::new(
            Binding {
                scene: u64::from(ordinal),
                area_ordinal: ordinal,
                entity_slot: 6950,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: actor,
                source_row: 1,
                name: "Gear supplier fixture".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
        )
        .unwrap()
    }
    #[test]
    fn progression_gear_requires_complete_exclusive_canonical_suppliers_and_preserves_prices() {
        let areas = SUPPLIERS.map(|(actor, ordinal)| area(actor, ordinal));
        let before = [0, 1].map(|i| {
            Definition::new(
                &areas[i],
                SUPPLIERS[i].0,
                predecessor_offers(SUPPLIERS[i].0).unwrap(),
            )
            .unwrap()
        });
        assert!(!validate_sources(&before.iter().collect::<Vec<_>>()).unwrap());
        let after = [0, 1].map(|i| extend_shop(&areas[i], &before[i]).unwrap());
        assert!(validate_sources(&after.iter().collect::<Vec<_>>()).unwrap());
        validate_populations(&areas, &after.iter().collect::<Vec<_>>()).unwrap();
        assert!(validate_sources(&[&after[0], &before[1]]).is_err());
        assert!(validate_sources(&[&after[0], &after[1], &after[1]]).is_err());
        for i in 0..2 {
            for old in before[i].offers() {
                assert_eq!(after[i].offer(old.item), Some(*old));
            }
            assert_eq!(
                Definition::decode(&after[i].encode(), &areas[i]).unwrap(),
                after[i]
            );
            // The leveling stage alone stays on the progression feature revision.
            assert_eq!(&after[i].encode()[8..12], &18u32.to_le_bytes());
            assert!(!after[i]
                .offers()
                .iter()
                .any(|o| crate::endgame_gear::contains(o.item)));
            let mut stock = after[i].offers().to_vec();
            let changed = stock.iter_mut().find(|o| contains(o.item)).unwrap();
            changed.buy += 1;
            let wrong = Definition::new(&areas[i], SUPPLIERS[i].0, stock).unwrap();
            let candidates = if i == 0 {
                [&wrong, &after[1]]
            } else {
                [&after[0], &wrong]
            };
            assert!(validate_sources(&candidates).is_err());
            let mut stock = before[i].offers().to_vec();
            stock[0].buy += 1;
            let wrong = Definition::new(&areas[i], SUPPLIERS[i].0, stock).unwrap();
            assert!(extend_shop(&areas[i], &wrong).is_err());
        }
        let mut tampered = after[0].encode();
        tampered[24] ^= 1;
        assert!(Definition::decode(&tampered, &areas[0]).is_err());
        assert!(validate_populations(&areas[..1], &after.iter().collect::<Vec<_>>()).is_err());
    }
    #[test]
    fn progression_gear_paid_shops_preserve_career_and_reject_unpaid_duplicate_or_resale_atomically(
    ) {
        use crate::{campaign::Campaign, jobs::Job, journey::Journey, loadout::Slot};
        let mut career =
            Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(11)
                    .unwrap(),
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        let mut bag = Bag::default();
        bag.enable_loadout(career, Journey::Available).unwrap();
        let earned = career;
        let mut wallet = crate::currency::Wallet::default().prepare();
        let weapon_area = area(WEAPON_SUPPLIER, 244);
        let armor_area = area(ARMOR_SUPPLIER, 248);
        let weapon_shop = Definition::new(
            &weapon_area,
            WEAPON_SUPPLIER,
            offers_for(WEAPON_SUPPLIER).unwrap(),
        )
        .unwrap();
        let armor_shop = Definition::new(
            &armor_area,
            ARMOR_SUPPLIER,
            offers_for(ARMOR_SUPPLIER).unwrap(),
        )
        .unwrap();
        let before = (career, bag, wallet);
        assert!(weapon_shop
            .trade_character(
                &mut career,
                &mut bag,
                &mut wallet,
                Item::BrassBaghnakhs,
                1,
                false
            )
            .is_err());
        assert_eq!((career, bag, wallet), before);
        assert!(wallet.credit(1977));
        weapon_shop
            .trade_character(
                &mut career,
                &mut bag,
                &mut wallet,
                Item::BrassBaghnakhs,
                1,
                false,
            )
            .unwrap();
        assert_eq!(wallet.gil(), 367);
        armor_shop
            .trade_character(&mut career, &mut bag, &mut wallet, Item::BrassCap, 1, false)
            .unwrap();
        assert_eq!(wallet.gil(), 0);
        assert_eq!(career, earned);
        assert_eq!(bag.count(Item::BrassBaghnakhs), 1);
        assert_eq!(bag.count(Item::BrassCap), 1);
        assert!(bag.equip(Some(Item::BrassBaghnakhs), career));
        assert!(bag.equip_slot(Slot::Head, Some(Item::BrassCap), career));
        assert_eq!(bag.loadout.defense(), 5);
        let bought = (career, bag, wallet);
        assert!(weapon_shop
            .trade_character(
                &mut career,
                &mut bag,
                &mut wallet,
                Item::BrassBaghnakhs,
                1,
                true
            )
            .is_err());
        assert_eq!((career, bag, wallet), bought);
        assert!(wallet.credit(5000));
        let room = (bag.capacity() - bag.used()) as u16;
        assert!(bag.add(Item::BrassBaghnakhs, room));
        let funded = (career, bag, wallet);
        assert!(weapon_shop
            .trade_character(
                &mut career,
                &mut bag,
                &mut wallet,
                Item::BrassBaghnakhs,
                1,
                false
            )
            .is_err());
        assert_eq!((career, bag, wallet), funded);
    }
}
