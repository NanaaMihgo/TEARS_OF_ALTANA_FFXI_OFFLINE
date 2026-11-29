//! One exact additive paid stock stage for the gear and blade breadth packs.
//! Earlier stock and rules remain immutable. Both ordinary suppliers must carry
//! the whole stage before the campaign advertises its acquisition as complete.
use crate::{
    area::Definition as Area,
    area_shop::{Definition as Shop, Offer},
    inventory::Item,
};

pub const SUPPLIERS: [(u32, u16); 2] = [
    (crate::gear_extensions::WEAPON_SUPPLIER, 244),
    (crate::gear_extensions::ARMOR_SUPPLIER, 248),
];
pub const COUNT: usize = crate::gear_extensions::COUNT + crate::blade_gear::COUNT;
pub const POLICY_MARKERS: [(&str, &str); 4] = [
    (
        "ranged-weapon-skills.rules",
        crate::ranged_weapon_skills::SOURCE,
    ),
    ("blade-skills.rules", crate::blade_skills::SOURCE),
    ("blade-gear.rules", crate::blade_gear::SOURCE),
    ("gear-extensions.rules", crate::gear_extensions::SOURCE),
];
pub fn identity() -> u64 {
    let mut bytes = b"wave-b-paid-gear-and-weapon-skills-v1\0".to_vec();
    for (name, source) in POLICY_MARKERS {
        bytes.extend(name.as_bytes());
        bytes.push(0);
        bytes.extend(source.as_bytes());
    }
    crate::area::fingerprint(&bytes)
}

pub fn contains(item: Item) -> bool {
    crate::gear_extensions::contains(item)
        || (crate::blade_gear::ITEM_BASE
            ..crate::blade_gear::ITEM_BASE + crate::blade_gear::COUNT as u32)
            .contains(&(item as u32))
}
pub fn offers_for(actor: u32) -> Result<Vec<Offer>, String> {
    let mut offers = crate::gear_extensions::offers_for(actor)?;
    if actor == crate::blade_gear::SUPPLIER {
        offers.extend(crate::blade_gear::offers()?);
    }
    offers.sort_unstable_by_key(|offer| offer.item as u32);
    if offers.windows(2).any(|pair| pair[0].item == pair[1].item) {
        return Err("Duplicate Wave B offer".into());
    }
    Ok(offers)
}
pub fn validate_definition() -> Result<(), String> {
    crate::gear_extensions::validate_runtime()?;
    crate::blade_gear::validate_definition()?;
    let all = SUPPLIERS
        .into_iter()
        .map(|(actor, _)| offers_for(actor))
        .collect::<Result<Vec<_>, _>>()?;
    if all.iter().map(Vec::len).sum::<usize>() != COUNT
        || all
            .iter()
            .flatten()
            .any(|offer| offer.buy == 0 || offer.sell != 0 || !contains(offer.item))
    {
        return Err("Incomplete Wave B stock policy".into());
    }
    Ok(())
}
/// The exact v22 terminal equipment predecessor, including the six prior
/// endgame effect/ranged rows. Every price and item remains byte-equivalent.
pub fn predecessor_stock(actor: u32) -> Result<Vec<Offer>, String> {
    let mut offers = crate::endgame_gear::predecessor_stock(actor)?;
    offers.extend(crate::endgame_gear::offers_for(actor)?);
    offers.sort_unstable_by_key(|offer| offer.item as u32);
    if offers.windows(2).any(|pair| pair[0].item == pair[1].item) {
        return Err("Duplicate Wave B predecessor offer".into());
    }
    Ok(offers)
}
pub fn extend_shop(area: &Area, before: &Shop) -> Result<Shop, String> {
    validate_definition()?;
    before.validate_area(area)?;
    crate::gear_extensions::validate_area(area)?;
    let (_, ordinal) = SUPPLIERS
        .iter()
        .find(|(actor, _)| *actor == before.actor())
        .ok_or("Unknown Wave B supplier")?;
    if area.binding().area_ordinal != *ordinal
        || before.offers() != predecessor_stock(before.actor())?
    {
        return Err("Wave B supplier predecessor differs; preserve original".into());
    }
    let mut offers = before.offers().to_vec();
    offers.extend(offers_for(before.actor())?);
    Shop::new(area, before.actor(), offers)
}
/// Upstream exact-stock validators add this stage only when a loaded shop
/// carries it. The full-stage gate below then rejects missing or altered rows.
pub fn additional_offers(shop: &Shop) -> Result<Vec<Offer>, String> {
    if shop.offers().iter().any(|offer| contains(offer.item)) {
        offers_for(shop.actor())
    } else {
        Ok(Vec::new())
    }
}
pub fn validate_sources(shops: &[&Shop]) -> Result<bool, String> {
    validate_definition()?;
    if !shops
        .iter()
        .any(|shop| shop.offers().iter().any(|offer| contains(offer.item)))
    {
        return Ok(false);
    }
    for (actor, _) in SUPPLIERS {
        let sources: Vec<_> = shops.iter().filter(|shop| shop.actor() == actor).collect();
        if sources.len() != 1 {
            return Err("Wave B requires both unique equipment suppliers".into());
        }
        let mut expected = predecessor_stock(actor)?;
        expected.extend(offers_for(actor)?);
        expected.sort_unstable_by_key(|offer| offer.item as u32);
        if sources[0].offers() != expected {
            return Err("Wave B stock is partial, repriced or changes its predecessor".into());
        }
    }
    for (actor, _) in SUPPLIERS {
        for offer in offers_for(actor)? {
            if shops
                .iter()
                .filter(|shop| shop.offer(offer.item).is_some())
                .count()
                != 1
            {
                return Err("Wave B item is not offered exactly once".into());
            }
        }
    }
    crate::gear_extensions::validate_sources(shops)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::{Actor, Binding, Role};
    use glam::Vec3;
    fn area(actor: u32) -> Area {
        let (_, ordinal, name) = crate::gear_extensions::SUPPLIERS
            .iter()
            .find(|(id, _, _)| *id == actor)
            .unwrap();
        Area::new_with_spawn(
            Binding {
                scene: crate::landscapes::VERIFIED
                    .iter()
                    .find(|landscape| landscape.area == *ordinal)
                    .unwrap()
                    .scene,
                area_ordinal: *ordinal,
                entity_slot: 1,
                entity_source: 2,
                area_source: 3,
            },
            vec![Actor {
                id: actor,
                source_row: 1,
                name: (*name).into(),
                home: Vec3::Z * 2.,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
            Vec3::ZERO,
        )
        .unwrap()
    }
    #[test]
    fn wave_b_supplies_extend_exact_predecessors_and_require_both_complete_sources() {
        validate_definition().unwrap();
        let a = area(SUPPLIERS[0].0);
        let b = area(SUPPLIERS[1].0);
        let old_a = Shop::new(
            &a,
            SUPPLIERS[0].0,
            predecessor_stock(SUPPLIERS[0].0).unwrap(),
        )
        .unwrap();
        let old_b = Shop::new(
            &b,
            SUPPLIERS[1].0,
            predecessor_stock(SUPPLIERS[1].0).unwrap(),
        )
        .unwrap();
        assert!(!validate_sources(&[&old_a, &old_b]).unwrap());
        let new_a = extend_shop(&a, &old_a).unwrap();
        let new_b = extend_shop(&b, &old_b).unwrap();
        assert_eq!(
            u32::from_le_bytes(old_a.encode()[8..12].try_into().unwrap()),
            22
        );
        assert_eq!(
            u32::from_le_bytes(new_a.encode()[8..12].try_into().unwrap()),
            45
        );
        assert_eq!(new_a.offers().len(), 90);
        assert_eq!(new_b.offers().len(), 95);
        for offer in old_a.offers() {
            assert_eq!(new_a.offer(offer.item), Some(*offer));
        }
        for offer in old_b.offers() {
            assert_eq!(new_b.offer(offer.item), Some(*offer));
        }
        assert!(validate_sources(&[&new_a, &new_b]).unwrap());
        assert!(validate_sources(&[&new_a, &old_b]).is_err());
        assert!(validate_sources(&[&new_a]).is_err());
        assert_eq!(additional_offers(&old_a).unwrap(), Vec::<Offer>::new());
        assert_eq!(
            additional_offers(&new_a).unwrap(),
            offers_for(new_a.actor()).unwrap()
        );
        let mut changed = new_b.offers().to_vec();
        changed[0].buy += 1;
        let changed = Shop::new(&b, SUPPLIERS[1].0, changed).unwrap();
        assert!(validate_sources(&[&new_a, &changed]).is_err());
        assert!(
            extend_shop(&a, &new_a).is_err(),
            "an explicit successor is never mistaken for the predecessor"
        );
        let encoded = new_a.encode();
        assert_eq!(Shop::decode(&encoded, &a).unwrap(), new_a);
    }
}
