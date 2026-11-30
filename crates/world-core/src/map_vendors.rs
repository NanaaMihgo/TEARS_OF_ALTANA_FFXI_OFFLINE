//! The map vendors (LandSandBoat's `xi.maps`): residents whose owned menu
//! event sells area maps as key items.
//!
//! `content/lsb/map-vendors.tsv` (LandSandBoat, GPL-3.0-or-later, a data
//! copy) holds each vendor's menu event and each map's menu number, key item
//! and price. The menu is the client's own: its parameters are three masks
//! of the maps already held (a set bit hides a row), and each purchase the
//! player confirms is an event update whose option is the map's menu number
//! in the high word and 1 in the low four bits (checked on the owned Port
//! San d'Oria 567 with `event_run`).
//!
//! ENGINE-AUTHORED:
//! - A map bought is a key item of the quest ledger (`crate::quest_log`).
//!   It changes nothing on the map screen: the engine draws its own local
//!   map of every area.
//! - The purchases of one visit are settled when the menu closes (the
//!   engine's event player answers updates from a fixed list, so the open
//!   menu keeps listing a map just bought; a second purchase of it is
//!   refused when settled).
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/map-vendors.tsv");

/// The maps of the vendors' menu.
pub const MAPS: usize = 72;
/// LandSandBoat's key item number of the Map of Norg (the engine's own
/// `KeyItem::MapOfNorg`, a mission reward, is the same map).
pub const MAP_OF_NORG: u16 = 417;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vendor {
    pub zone: u16,
    pub npc: String,
    pub event: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Map {
    /// Its number in the menu (the masks' bit, the update's high word).
    pub number: u8,
    pub key_item: u16,
    pub price: u32,
}

pub struct Table {
    pub vendors: Vec<Vendor>,
    pub maps: Vec<Map>,
}

pub fn parse(source: &str) -> Result<Table, String> {
    let (mut vendors, mut maps) = (Vec::new(), Vec::new());
    for (n, line) in source.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = || format!("map-vendors.tsv line {}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        let num = |s: &str| s.parse::<u32>().map_err(|_| bad());
        match (f[0], f.len()) {
            ("vendor", 4) => vendors.push(Vendor {
                zone: u16::try_from(num(f[1])?).map_err(|_| bad())?,
                npc: f[2].replace('_', " "),
                event: u16::try_from(num(f[3])?).map_err(|_| bad())?,
            }),
            ("map", 4) => {
                let map = Map {
                    number: u8::try_from(num(f[1])?).map_err(|_| bad())?,
                    key_item: u16::try_from(num(f[2])?).map_err(|_| bad())?,
                    price: num(f[3])?,
                };
                if usize::from(map.number) != maps.len()
                    || map.key_item > crate::quest_log::MAX_KEY_ITEM
                    || map.price > crate::currency::MAX_GIL
                {
                    return Err(bad());
                }
                maps.push(map);
            }
            _ => return Err(bad()),
        }
    }
    if maps.len() != MAPS || vendors.is_empty() {
        return Err("map-vendors.tsv: 72 maps and their vendors".into());
    }
    Ok(Table { vendors, maps })
}

pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/map-vendors.tsv"))
}

/// The vendor named `npc` of `zone`.
pub fn vendor(zone: u16, npc: &str) -> Option<&'static Vendor> {
    table()
        .vendors
        .iter()
        .find(|v| v.zone == zone && v.npc == npc)
}

/// Whether `zone`/`event` is a vendor's menu.
pub fn menu(zone: u16, event: u16) -> bool {
    table()
        .vendors
        .iter()
        .any(|v| v.zone == zone && v.event == event)
}

/// The menu's parameters: the masks of the maps `held` holds.
pub fn masks(held: impl Fn(u16) -> bool) -> [i32; 8] {
    let mut p = [0i32; 8];
    for m in &table().maps {
        if held(m.key_item) {
            p[usize::from(m.number / 32)] |= 1 << (m.number % 32);
        }
    }
    p
}

/// The map an event update's `option` buys (its low four bits 1, the menu
/// number in its high word).
pub fn purchase(option: i32) -> Option<&'static Map> {
    if option & 0xf != 1 {
        return None;
    }
    table().maps.get(usize::try_from(option >> 16).ok()?)
}

/// The map of area `zone`, when a map bears that area's own name ("Map of
/// the Dangruf Wadi" for Dangruf Wadi). ENGINE-AUTHORED from the two names
/// (the map's LandSandBoat name, the area's owned name): a regional map
/// (the San d'Oria area, the Kuzotz region ...) names no single area, so the
/// areas it covers have none here.
pub fn map_of(zone: u16) -> Option<&'static Map> {
    static BY_ZONE: OnceLock<std::collections::BTreeMap<u16, usize>> = OnceLock::new();
    let by_zone = BY_ZONE.get_or_init(|| {
        let plain = |s: &str| {
            s.to_lowercase()
                .replace("the ", "")
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
        };
        let maps: Vec<(String, usize)> = table()
            .maps
            .iter()
            .enumerate()
            .filter_map(|(i, m)| {
                let name = crate::quest_log::key_item_name(m.key_item);
                name.strip_prefix("Map of ").map(|n| (plain(n), i))
            })
            .collect();
        (0..512u16)
            .filter_map(|zone| {
                let area = plain(crate::warp_network::area_name(zone)?);
                maps.iter()
                    .find(|(n, _)| *n == area)
                    .map(|(_, i)| (zone, *i))
            })
            .collect()
    });
    by_zone.get(&zone).map(|i| &table().maps[*i])
}

/// With the session's owned maps on (`session_rules::Rules::owned_maps`),
/// whether the local map of `zone` is withheld: the area has a map of its
/// own and `held` does not hold it.
pub fn withheld(zone: u16, held: impl Fn(u16) -> bool) -> bool {
    map_of(zone).is_some_and(|m| !held(m.key_item))
}

/// The key items the menus name (the events cache keeps their names).
pub fn key_items() -> impl Iterator<Item = u32> {
    table().maps.iter().map(|m| u32::from(m.key_item))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_holds_the_vendors_and_their_seventy_two_maps() {
        let t = table();
        assert_eq!((t.vendors.len(), t.maps.len()), (12, 72));
        // Every vendor is a resident of the npc list.
        for v in &t.vendors {
            assert!(
                crate::lsb_npcs::rows()
                    .iter()
                    .any(|r| r.zone == v.zone && r.name == v.npc),
                "{}",
                v.npc
            );
        }
        let elesca = vendor(231, "Elesca").unwrap();
        assert_eq!(elesca.event, 567);
        assert!(menu(231, 567) && !menu(231, 568));
        // The San d'Oria area map: number 0, key item 385, 200 gil.
        assert_eq!(
            t.maps[0],
            Map {
                number: 0,
                key_item: 385,
                price: 200
            }
        );
        // The masks: bit = menu number, 32 to a parameter.
        let p = masks(|k| k == 385 || k == t.maps[33].key_item || k == t.maps[71].key_item);
        assert_eq!((p[0], p[1], p[2]), (1, 2, 1 << 7));
        // An update's option: the menu number in the high word, 1 below.
        assert_eq!(purchase(3 << 16 | 1), Some(&t.maps[3]));
        assert_eq!(purchase(3 << 16), None);
        assert_eq!(purchase(72 << 16 | 1), None);
        assert_eq!(purchase(-1), None);
        assert!(parse("map\t1\t385\t200\n").is_err());
        // An area with a map of its own name: Dangruf Wadi (191, key 392),
        // Davoi (149), the Maze of Shakhrami (198). A field under a
        // regional map has none.
        assert_eq!(map_of(191).map(|m| m.key_item), Some(392));
        assert!(map_of(149).is_some() && map_of(198).is_some());
        assert_eq!(map_of(100), None, "West Ronfaure: the San d'Oria area map");
        assert!(withheld(191, |_| false) && !withheld(191, |k| k == 392));
        assert!(!withheld(100, |_| false));
        let own = (0..512u16).filter(|z| map_of(*z).is_some()).count();
        assert!(own >= 30, "{own}");
    }
}
