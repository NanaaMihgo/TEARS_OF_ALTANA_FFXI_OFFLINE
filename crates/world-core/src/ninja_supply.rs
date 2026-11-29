//! Authored offline Ninja supplier: ninjutsu scrolls and family tools. Ninja
//! stays gated. The stand-in vendor is the loaded Southern San d'Oria troupe
//! actor already supplying Bard stock (`bard_items::SUPPLIER`), not a retail
//! Tenshodo/Norg vendor. Prices and the tool set size are authored offline
//! policy, not retail vendor data. The four rows without a retained scroll
//! are never stock.
use crate::{inventory::Item, ninja_catalog::NINJUTSU};

/// Tools are sold in authored sets of this many.
pub const TOOL_SET: u16 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub item: Item,
    pub count: u16,
    pub price: u32,
    /// A scroll's row native; `None` for tools.
    pub teaches: Option<u16>,
}

/// The offer for a supplied item, if it is Ninja stock.
pub fn offer(item: Item) -> Option<Offer> {
    if let Some(row) = crate::ninja_catalog::by_scroll(item) {
        return Some(Offer {
            item,
            count: 1,
            // Authored: 100 gil plus 60 per native level, as Bard scrolls.
            price: 100 + 60 * u32::from(row.level),
            teaches: Some(row.native),
        });
    }
    NINJUTSU
        .iter()
        .any(|n| n.family.tool_item() == item)
        .then_some(Offer {
            item,
            count: TOOL_SET,
            // Authored: 30 gil per tool.
            price: 30 * u32::from(TOOL_SET),
            teaches: None,
        })
}

/// Every stocked item, scrolls first in catalog order, then tools.
pub fn stock() -> Vec<Item> {
    let mut out: Vec<Item> = NINJUTSU
        .iter()
        .filter_map(crate::ninja_catalog::scroll_item)
        .collect();
    for n in NINJUTSU {
        let tool = n.family.tool_item();
        if !out.contains(&tool) {
            out.push(tool);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ninja_stock_is_29_scrolls_and_13_tools_with_authored_prices() {
        let stock = stock();
        assert_eq!(stock.len(), 29 + 13);
        assert!(stock.iter().all(|i| offer(*i).is_some()));
        let katon = offer(Item::KatonIchiScroll).unwrap();
        assert_eq!(
            (katon.count, katon.price, katon.teaches),
            (1, 1000, Some(320))
        );
        let shihei = offer(Item::Shihei).unwrap();
        assert_eq!((shihei.count, shihei.price), (12, 360));
        assert!(offer(Item::EchoDrops).is_none());
    }
}
