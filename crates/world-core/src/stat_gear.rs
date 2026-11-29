//! Owned unconditional signed attributes. No latent, resource or unknown effects
//! are silently treated as ordinary stat gear. Supply/prices are offline policy.
use crate::{inventory::Item, loadout::Armor};
use std::sync::OnceLock;
pub const SOURCE: &str = include_str!("../content/campaign/stat-gear.txt");
pub fn catalog() -> Result<&'static [Armor], String> {
    static DATA: OnceLock<Result<Vec<Armor>, String>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut lines = SOURCE.lines().filter(|l| !l.starts_with('#'));
        if lines.next() != Some("FFXI_STAT_GEAR 1") {
            return Err("Unknown stat gear revision".into());
        }
        let mut result = Vec::<Armor>::new();
        for line in lines {
            let f = line.split_whitespace().collect::<Vec<_>>();
            if f.len() != 15 {
                return Err("Invalid stat gear row".into());
            }
            let n = |i: usize| f[i].parse::<u32>().map_err(|_| "Invalid stat gear number");
            let mut modifiers = [0; 7];
            for (i, m) in modifiers.iter_mut().enumerate() {
                *m = f[i + 6]
                    .parse::<i16>()
                    .map_err(|_| "Invalid signed gear modifier")?;
            }
            let a = Armor {
                item: Item::decode(n(0)?)?,
                revision: 1,
                key: f[1].into(),
                level: n(2)?.try_into().map_err(|_| "Gear level overflow")?,
                slots: u16::from_str_radix(f[3], 16).map_err(|_| "Gear slots")?,
                jobs: u32::from_str_radix(f[4], 16).map_err(|_| "Gear jobs")?,
                defense: n(5)?.try_into().map_err(|_| "Gear defense")?,
                modifiers,
                buy: n(13)?,
                sell: 0,
            };
            if !matches!(f[14], "0" | "1")
                || (f[14] == "1") != a.item.stars_rare()
                || !a.key.starts_with("gear.stat.")
                || !(1..=75).contains(&a.level)
                || !matches!(a.slots, 0x1800 | 0x6000)
                || a.jobs != 0x7ffffe
                || a.defense > 99
                || a.buy == 0
                || modifiers.iter().any(|m| !(-99..=99).contains(m))
                || modifiers == [0; 7]
                || result
                    .iter()
                    .any(|old| old.item == a.item || old.key == a.key)
            {
                return Err("Unsupported stat gear definition".into());
            }
            result.push(a);
        }
        if result.len() != 14 {
            return Err("Incomplete stat gear pack".into());
        }
        Ok(result)
    })
    .as_ref()
    .map(Vec::as_slice)
    .map_err(Clone::clone)
}
pub fn definition(item: Item) -> Option<&'static Armor> {
    catalog().ok()?.iter().find(|a| a.item == item)
}
pub fn offers() -> Result<Vec<crate::area_shop::Offer>, String> {
    Ok(catalog()?
        .iter()
        .map(|a| crate::area_shop::Offer {
            item: a.item,
            buy: a.buy,
            sell: 0,
        })
        .collect())
}
pub fn validate_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    let gear = catalog()?;
    if !shops
        .iter()
        .any(|s| gear.iter().any(|a| s.offer(a.item).is_some()))
    {
        return Ok(false);
    }
    let suppliers = shops
        .iter()
        .filter(|s| s.actor() == crate::additional_magic::SUPPLIER)
        .collect::<Vec<_>>();
    if suppliers.len() != 1
        || offers()?.iter().any(|o| {
            suppliers[0].offer(o.item) != Some(*o)
                || shops.iter().filter(|s| s.offer(o.item).is_some()).count() != 1
        })
    {
        return Err("Missing/conflicting stat gear supplier".into());
    }
    Ok(true)
}

pub fn describe(item: Item) -> Option<String> {
    let a = definition(item)?;
    let mut parts = Vec::new();
    if a.defense > 0 {
        parts.push(format!("DEF+{}", a.defense));
    }
    for stat in crate::attributes::Attribute::ALL {
        let n = a.modifiers[stat as usize];
        if n != 0 {
            parts.push(format!("{}{n:+}", stat.label()));
        }
    }
    Some(parts.join(" "))
}
