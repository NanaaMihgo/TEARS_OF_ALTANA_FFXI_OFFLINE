//! Complete equipment requirements for a presentation wardrobe.
//!
//! Drawn from the same catalogs as equip validation, including authored AF and
//! terminal equipment. This is a requirements inventory, not a claim that any
//! item has a verified model. Accessories/ammunition are never silently marked
//! invisible. Race restrictions and model evidence belong to the asset join.

use crate::{equipment, equipment_mods, inventory::Item, jobs::Job, loadout, ranged_gear};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Requirement {
    pub item: Item,
    pub slots: u16,
    pub jobs: u32,
    pub level: u8,
    pub authored: bool,
}

pub fn requirements() -> Result<Vec<Requirement>, String> {
    let jobs = Job::ROSTER
        .iter()
        .fold(0, |mask, job| mask | (1 << *job as u8));
    let mut rows = Vec::new();
    let mut add = |item: Item, slots, item_jobs, level| -> Result<(), String> {
        if item_jobs & jobs == 0 || level > 75 {
            return Ok(());
        }
        if rows.iter().any(|r: &Requirement| r.item == item) {
            return Err(format!("Duplicate wardrobe requirement: {}", item.label()));
        }
        if slots == 0 || level == 0 {
            return Err("Invalid wardrobe requirement".into());
        }
        rows.push(Requirement {
            item,
            slots,
            jobs: item_jobs & jobs,
            level,
            authored: crate::artifact_chains::tables()
                .iter()
                .any(|s| s.item == item)
                || crate::paladin_rewards::tables()
                    .iter()
                    .any(|s| s.item == item)
                || crate::dark_knight_rewards::tables()
                    .iter()
                    .any(|s| s.item == item)
                || crate::ranger_rewards::tables()
                    .iter()
                    .any(|s| s.item == item)
                || crate::samurai_rewards::tables()
                    .iter()
                    .any(|s| s.item == item)
                || equipment_mods::tables().iter().any(|s| s.item == item)
                || crate::gear_extensions::contains(item)
                || crate::blade_gear::definition(item).is_some(),
        });
        Ok(())
    };
    // re816: the Sowilo Claymore has no wardrobe row yet (a new row changes
    // the wardrobe identity the packaged avatar registry declares), so it
    // is not drawn; its stats and job gate still apply.
    // Nor do the kept Assault and Vigil weapons (`kept_gear`).
    for w in equipment::all_weapons().filter(|w| {
        w.item != crate::soa::SOWILO_CLAYMORE.item && !crate::kept_gear::is_gear(w.item)
    }) {
        add(w.item, 1, w.jobs, w.level)?;
    }
    // re847: nor does the kept story reward gear (`kept_gear`: drawn
    // through its own LandSandBoat model column, as `expansion_gear`).
    for a in loadout::all_armor().filter(|a| !crate::kept_gear::is_gear(a.item)) {
        add(a.item, a.slots, a.jobs, a.level)?;
    }
    for r in ranged_gear::catalog()?
        .iter()
        .chain(equipment_mods::ranged_catalog())
    {
        add(r.item, 1 << r.kind.slot() as u8, r.jobs, r.level)?;
    }
    for g in crate::gear_extensions::ranged_catalog() {
        add(g.item, 1 << g.kind.slot() as u8, g.jobs, g.level)?;
    }
    for g in crate::ranger_rewards::ranged_catalog()
        .iter()
        .chain(crate::corsair_gear::ranged_catalog())
        .chain(crate::dancer_gear::ranged_catalog())
    {
        add(g.item, 1 << g.kind.slot() as u8, g.jobs, g.level)?;
    }
    rows.sort_by_key(|r| r.item as u32);
    Ok(rows)
}

/// Required (item, equip slot) rows. Rings/ears and combined-slot clothing keep
/// every legal slot; renderer composition must interpret occupancy separately.
pub fn required_slots() -> Result<Vec<(Item, loadout::Slot)>, String> {
    Ok(requirements()?
        .into_iter()
        .flat_map(|r| {
            loadout::Slot::ALL
                .into_iter()
                .filter(move |s| r.slots & (1 << *s as u8) != 0)
                .map(move |s| (r.item, s))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn covers_every_registered_equip_item_and_all_authored_rewards() {
        let rows = requirements().unwrap();
        // Item decoding is the closed serialized inventory namespace; this
        // catches a catalog being added to equip validation but not the scope.
        for id in 0..=40109 {
            let Ok(item) = Item::decode(id) else { continue };
            // re801: the level-99 Geomancer/Rune Fencer gear draws through
            // its own LandSandBoat model column (`expansion_gear`), outside
            // the 1-75 wardrobe scope.
            // re816: so is the Sowilo Claymore (no wardrobe row yet).
            // re847: so does the kept story reward gear (`kept_gear`).
            let own = crate::expansion_gear::is_gear(item) || crate::kept_gear::is_gear(item);
            let registered = !own
                && item != crate::soa::SOWILO_CLAYMORE.item
                && equipment::definition(item).is_some()
                || !own && loadout::definition(item).is_some()
                || !own && ranged_gear::definition(item).is_some();
            if registered {
                assert!(rows.iter().any(|r| r.item == item), "missing {item:?}");
            }
        }
        for step in crate::artifact_chains::tables() {
            assert!(rows.iter().any(|r| r.item == step.item && r.authored));
        }
        for row in equipment_mods::tables() {
            assert!(rows.iter().any(|r| r.item == row.item && r.authored));
        }
        for step in crate::paladin_rewards::tables() {
            assert!(rows.iter().any(|r| r.item == step.item && r.authored));
        }
        assert_eq!(rows.iter().filter(|r| r.authored).count(), 123);
    }
    #[test]
    fn does_not_drop_accessories_ammo_or_alternate_legal_slots() {
        let slots = required_slots().unwrap();
        for required in [
            loadout::Slot::Ammo,
            loadout::Slot::RingLeft,
            loadout::Slot::RingRight,
            loadout::Slot::EarLeft,
            loadout::Slot::EarRight,
            loadout::Slot::Back,
        ] {
            assert!(
                slots.iter().any(|(_, slot)| *slot == required),
                "missing {required:?}"
            );
        }
    }
}
