//! re817: the field drop items and the crystals beside the hand-written
//! catalog. The list itself ([`table::ITEMS`]) is generated from
//! LandSandBoat's drop lists (`content/lsb/mob-drops.tsv`) and item_basic,
//! with each item's owned English name; this module answers for it.
use super::Item;

mod table;

/// One drop item's LandSandBoat facts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropItem {
    pub item: Item,
    /// The owned English name.
    pub name: &'static str,
    /// item_basic stackSize: the most one character holds (the engine's
    /// one-stack bag).
    pub stack: u16,
    /// item_basic RARE: one owned copy.
    pub rare: bool,
}

/// The eight elemental crystals, in LandSandBoat's element order (1 fire,
/// 2 ice, 3 wind, 4 earth, 5 lightning, 6 water, 7 light, 8 dark: item
/// 4095 + element).
pub const CRYSTALS: [Item; 8] = [
    Item::FireCrystal,
    Item::IceCrystal,
    Item::WindCrystal,
    Item::EarthCrystal,
    Item::LightningCrystal,
    Item::WaterCrystal,
    Item::LightCrystal,
    Item::DarkCrystal,
];

/// The eight clusters, in the same order (items 4104-4111).
pub const CLUSTERS: [Item; 8] = [
    Item::FireCluster,
    Item::IceCluster,
    Item::WindCluster,
    Item::EarthCluster,
    Item::LightningCluster,
    Item::WaterCluster,
    Item::LightCluster,
    Item::DarkCluster,
];

/// The crystal of a LandSandBoat element (1-8), if any.
pub fn crystal(element: u8) -> Option<Item> {
    CRYSTALS.get(usize::from(element.checked_sub(1)?)).copied()
}

fn find(id: u32) -> Option<&'static (Item, &'static str, u16, bool)> {
    table::ITEMS
        .binary_search_by_key(&id, |r| r.0 as u32)
        .ok()
        .map(|i| &table::ITEMS[i])
}

/// The drop item of a retail id.
pub(super) fn decode(id: u32) -> Option<Item> {
    find(id).map(|r| r.0)
}

/// The owned name of a drop item (only drop items reach here).
pub(super) fn label(item: Item) -> &'static str {
    find(item as u32).map_or("Item", |r| r.1)
}

/// A drop item's facts, `None` for the hand-written catalog.
pub fn drop_item(item: Item) -> Option<DropItem> {
    find(item as u32).map(|&(item, name, stack, rare)| DropItem {
        item,
        name,
        stack,
        rare,
    })
}

/// Every drop item, by id.
pub fn all() -> impl Iterator<Item = DropItem> {
    table::ITEMS
        .iter()
        .map(|&(item, name, stack, rare)| DropItem {
            item,
            name,
            stack,
            rare,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_sorted_and_every_row_decodes_to_itself() {
        assert!(table::ITEMS
            .windows(2)
            .all(|w| (w[0].0 as u32) < (w[1].0 as u32)));
        for d in all() {
            assert_eq!(Item::decode(d.item as u32), Ok(d.item));
            assert_eq!(d.item.label(), d.name);
            assert!(matches!(d.stack, 1 | 12 | 99), "{:?}", d.item);
            assert!(!d.rare || d.stack == 1, "{:?}", d.item);
        }
        assert!(table::ITEMS.len() > 400);
    }

    #[test]
    fn crystals_follow_the_element_order() {
        for (i, c) in CRYSTALS.iter().enumerate() {
            assert_eq!(*c as u32, 4096 + i as u32);
            assert_eq!(CLUSTERS[i] as u32, 4104 + i as u32);
            assert_eq!(crystal(i as u8 + 1), Some(*c));
            assert_eq!(drop_item(*c).unwrap().stack, 12);
        }
        assert_eq!(crystal(0), None);
        assert_eq!(crystal(9), None);
        assert_eq!(Item::FireCrystal.label(), "Fire Crystal");
        assert_eq!(Item::PetrifiedLog.label(), "Petrified Log");
        assert_eq!(drop_item(Item::GnoleClaw), None);
    }
}
