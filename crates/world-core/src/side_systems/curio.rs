//! The Curio Vendor Moogles of the three nations' ports: medicines,
//! ammunition in quivers and pouches, ninjutsu tools in toolbags, food,
//! Instant scrolls, treasure keys and gear for gil.
//!
//! Data `content/lsb/curio-stock.tsv` (LandSandBoat's stock and prices).
//! Without the Rhapsody in White the Moogle only talks; each row asks for a
//! Rhapsody of its own, and a row whose Rhapsody is not held is not shown.
use super::{num, rows};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../../content/lsb/curio-stock.tsv");
/// The Moogles' name (one in each of Port San d'Oria, Port Bastok and Port
/// Windurst).
pub const NAME: &str = "Curio Vendor Moogle";
pub const ZONES: [u16; 3] = [232, 236, 240];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Medicine,
    Ammunition,
    NinjutsuTools,
    FoodStuffs,
    Scrolls,
    Keys,
}
impl Kind {
    pub const ALL: [Self; 6] = [
        Self::Medicine,
        Self::Ammunition,
        Self::NinjutsuTools,
        Self::FoodStuffs,
        Self::Scrolls,
        Self::Keys,
    ];
    fn id(self) -> &'static str {
        match self {
            Self::Medicine => "medicine",
            Self::Ammunition => "ammunition",
            Self::NinjutsuTools => "ninjutsuTools",
            Self::FoodStuffs => "foodStuffs",
            Self::Scrolls => "scrolls",
            Self::Keys => "keys",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Medicine => "Medicine",
            Self::Ammunition => "Ammunition",
            Self::NinjutsuTools => "Ninjutsu tools",
            Self::FoodStuffs => "Foodstuffs",
            Self::Scrolls => "Scrolls and materials",
            Self::Keys => "Keys",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub kind: Kind,
    pub item: u16,
    pub price: u32,
    /// The Rhapsody key item it asks for.
    pub key: u16,
    /// The only area that sells it (0: all three).
    pub zone: u16,
}

pub fn parse(source: &'static str) -> Result<Vec<Offer>, String> {
    const T: &str = "curio-stock.tsv";
    let mut out = Vec::new();
    for (n, f) in rows(source).skip(1) {
        let bad = || format!("{T} line {n}");
        let [kind, item, _, price, key, zone] = f[..] else {
            return Err(bad());
        };
        out.push(Offer {
            kind: Kind::ALL
                .into_iter()
                .find(|k| k.id() == kind)
                .ok_or_else(bad)?,
            item: num(T, n, item)?,
            price: num(T, n, price)?,
            key: num(T, n, key)?,
            zone: num(T, n, zone)?,
        });
    }
    Ok(out)
}
pub fn stock() -> &'static [Offer] {
    static TABLE: OnceLock<Vec<Offer>> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("curio-stock.tsv"))
}
/// What the Moogle of `zone` sells of `kind` to who holds the keys `held`.
pub fn offers(zone: u16, kind: Kind, held: impl Fn(u16) -> bool) -> Vec<Offer> {
    stock()
        .iter()
        .filter(|o| o.kind == kind && (o.zone == 0 || o.zone == zone) && held(o.key))
        .copied()
        .collect()
}
/// Whether resident `id` is one of the Moogles.
pub fn is_moogle(id: u32) -> bool {
    crate::lsb_npcs::row(id).is_some_and(|r| r.name == NAME)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_port_has_its_moogle() {
        for zone in ZONES {
            let of = |r: &&crate::lsb_npcs::Row| r.name == NAME;
            assert_eq!(crate::lsb_npcs::area_npcs(zone).filter(of).count(), 1);
        }
    }
    #[test]
    fn the_stock_is_whole_and_can_all_be_held() {
        assert!(stock().len() > 200);
        for kind in Kind::ALL {
            assert!(!offers(232, kind, |_| true).is_empty(), "{kind:?}");
            assert!(offers(232, kind, |_| true).len() < 200);
            assert!(offers(232, kind, |_| false).is_empty());
        }
        for o in stock() {
            let held = crate::inventory::Item::decode(u32::from(o.item)).is_ok()
                || crate::crafting::satchel_item(o.item);
            assert!(
                held && o.price > 0 && (2884..=2892).contains(&o.key),
                "{o:?}"
            );
        }
    }
}
