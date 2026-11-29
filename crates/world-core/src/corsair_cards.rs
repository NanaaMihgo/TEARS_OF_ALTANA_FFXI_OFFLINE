//! Corsair cards and Quick Draw. Card identities, names and stack 99 are
//! verified against the retained `target/windower-items.lua` (Fire Card 2176
//! … Dark Card 2183). Quick Draw's level, recast, potency, range and the card
//! price are authored offline policy, not certified retail values. The
//! stand-in vendor is the authored Southern San d'Oria troupe supplier already
//! used for Bard and Ninja stock. Corsair stays gated.
use crate::inventory::Item;

/// (card, resource element: 0 fire … 5 water, 6 light, 7 dark).
pub const CARDS: [(Item, u8); 8] = [
    (Item::FireCard, 0),
    (Item::IceCard, 1),
    (Item::WindCard, 2),
    (Item::EarthCard, 3),
    (Item::ThunderCard, 4),
    (Item::WaterCard, 5),
    (Item::LightCard, 6),
    (Item::DarkCard, 7),
];
pub const QUICK_DRAW_LEVEL: u8 = 40;
pub const QUICK_DRAW_RECAST: u16 = 60 * 60;
/// Cards are sold in authored sets of this many, at 20 gil each.
pub const CARD_SET: u16 = 12;
pub const CARD_SET_PRICE: u32 = 20 * CARD_SET as u32;

pub fn card(index: u8) -> Option<(Item, u8)> {
    CARDS.get(usize::from(index)).copied()
}
pub fn is_card(item: Item) -> bool {
    CARDS.iter().any(|(c, _)| *c == item)
}
/// Authored Quick Draw potency before the resistance divisor.
pub fn potency(level: u8) -> u16 {
    30 + 3 * u16::from(level)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eight_typed_cards_decode_by_their_native_ids() {
        for (i, (item, element)) in CARDS.iter().enumerate() {
            assert_eq!(*item as u32, 2176 + i as u32);
            assert_eq!(Item::decode(*item as u32).unwrap(), *item);
            assert_eq!(usize::from(*element), i);
        }
        assert_eq!(Item::FireCard.label(), "Fire Card");
        assert!(card(8).is_none());
        assert_eq!(potency(75), 255);
    }
}
