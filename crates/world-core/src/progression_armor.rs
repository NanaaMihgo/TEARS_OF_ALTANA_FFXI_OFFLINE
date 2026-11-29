//! Bounded owned armor progression. Metadata is observed; always-available
//! Selbina supply and prices are authored offline alternatives, without resale.
//! Hidden/latent/resource/accuracy/attack effects are outside this selection.
use crate::{inventory::Item, loadout::Armor};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/progression-armor.txt");
pub const SUPPLIER: u32 = 17_793_038;
pub const COUNT: usize = 52;

fn parse(source: &str) -> Result<Vec<Armor>, String> {
    let mut lines = source
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'));
    if lines.next() != Some("FFXI_PROGRESSION_ARMOR 1") {
        return Err("Unknown progression armor revision".into());
    }
    let mut out = Vec::<Armor>::new();
    for line in lines {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if fields.len() != 14 || out.len() == COUNT {
            return Err("Invalid progression armor row".into());
        }
        let number = |i: usize| fields[i].parse::<u32>().map_err(|_| "Armor number");
        let mut modifiers = [0; 7];
        for (i, modifier) in modifiers.iter_mut().enumerate() {
            *modifier = fields[i + 6].parse::<i16>().map_err(|_| "Armor modifier")?;
        }
        let armor = Armor {
            item: Item::decode(number(0)?)?,
            revision: 1,
            key: fields[1].into(),
            level: number(2)?.try_into().map_err(|_| "Armor level")?,
            slots: u16::from_str_radix(fields[3], 16).map_err(|_| "Armor slots")?,
            jobs: u32::from_str_radix(fields[4], 16).map_err(|_| "Armor jobs")?,
            defense: number(5)?.try_into().map_err(|_| "Armor DEF")?,
            modifiers,
            buy: number(13)?,
            sell: 0,
        };
        if !armor.key.starts_with("gear.progression.")
            || !armor.key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.')
            || !(9..=75).contains(&armor.level)
            || !matches!(armor.slots, 0x10 | 0x20 | 0x40 | 0x80 | 0x100)
            || armor.jobs & 0x7e == 0
            || armor.jobs & !0x7ffffe != 0
            || !(1..=999).contains(&armor.defense)
            || modifiers.iter().any(|v| !(-99..=99).contains(v))
            || armor.buy == 0
            || armor.item.stars_rare()
            || out.iter().any(|old| old.item == armor.item || old.key == armor.key)
            // These two catalogs are frozen predecessors. Do not recurse through
            // loadout::definition/all_armor while this OnceLock is initializing.
            || crate::loadout::catalog()?.iter().any(|old| old.item == armor.item)
            || crate::stat_gear::catalog()?.iter().any(|old| old.item == armor.item)
        {
            return Err("Unsupported/conflicting progression armor definition".into());
        }
        out.push(armor);
    }
    if out.len() != COUNT {
        return Err("Incomplete progression armor catalog".into());
    }
    Ok(out)
}

pub fn catalog() -> Result<&'static [Armor], String> {
    static DATA: OnceLock<Result<Vec<Armor>, String>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE))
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
    let armor = catalog()?;
    if !shops
        .iter()
        .any(|s| armor.iter().any(|a| s.offer(a.item).is_some()))
    {
        return Ok(false);
    }
    let suppliers = shops
        .iter()
        .filter(|s| s.actor() == SUPPLIER)
        .collect::<Vec<_>>();
    if suppliers.len() != 1
        || offers()?.iter().any(|offer| {
            suppliers[0].offer(offer.item) != Some(*offer)
                || shops
                    .iter()
                    .filter(|s| s.offer(offer.item).is_some())
                    .count()
                    != 1
        })
    {
        return Err("Missing/conflicting progression armor supplier".into());
    }
    Ok(true)
}

pub fn describe(item: Item) -> Option<String> {
    let armor = definition(item)?;
    let mut parts = vec![format!("DEF+{}", armor.defense)];
    for stat in crate::attributes::Attribute::ALL {
        let value = armor.modifiers[stat as usize];
        if value != 0 {
            parts.push(format!("{}{value:+}", stat.label()));
        }
    }
    Some(parts.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progression_armor_tiers_cover_every_starting_job_and_main_slot_without_free_stats() {
        let armor = catalog().unwrap();
        for job in crate::jobs::Job::ALL {
            for (level, minimum) in [(21, 11), (40, 28), (53, 48), (75, 48)] {
                for slot in [0x10, 0x20, 0x40, 0x80, 0x100] {
                    assert!(
                        armor.iter().any(|a| a.level >= minimum
                            && a.level <= level
                            && a.slots == slot
                            && a.jobs & (1 << job as u8) != 0),
                        "missing {job:?} level{level} slot{slot:04x}"
                    );
                }
            }
        }
        assert_eq!(offers().unwrap().len(), COUNT);
        assert!(offers().unwrap().iter().all(|o| o.buy > 0 && o.sell == 0));
        assert_eq!(
            definition(Item::VelaJustaucorps).unwrap().modifiers,
            [0, 0, 0, 0, 2, 2, 2]
        );
        assert_eq!(describe(Item::StyrneByrnie).unwrap(), "DEF+42 STR+2 VIT+2");
        assert!(crate::loadout::catalog()
            .unwrap()
            .iter()
            .all(|old| armor.iter().all(|new| old.item != new.item)));
        assert!(definition(Item::BronzeHarness).is_none());
        assert!(!validate_sources(&[]).unwrap());
    }
    #[test]
    fn progression_armor_supplier_rejects_partial_wrong_price_duplicate_and_wrong_actor() {
        use crate::area::{Actor, Binding, Definition, Role};
        let other = SUPPLIER + 1;
        let area = Definition::new(
            Binding {
                scene: 42,
                area_ordinal: 248,
                entity_slot: 6968,
                entity_source: 1,
                area_source: 2,
            },
            [SUPPLIER, other]
                .into_iter()
                .enumerate()
                .map(|(i, id)| Actor {
                    id,
                    source_row: i as u32 + 1,
                    name: format!("Diagnostic supplier{i}"),
                    home: glam::Vec3::new(i as f32, 0., 0.),
                    radius: 0.3,
                    height: 1.,
                    role: Role::Interactable,
                })
                .collect(),
        )
        .unwrap();
        let offers = offers().unwrap();
        let shop = crate::area_shop::Definition::new(&area, SUPPLIER, offers.clone()).unwrap();
        assert!(validate_sources(&[&shop]).unwrap());
        let partial =
            crate::area_shop::Definition::new(&area, SUPPLIER, offers[..offers.len() - 1].to_vec())
                .unwrap();
        assert!(validate_sources(&[&partial]).is_err());
        let mut altered = offers.clone();
        altered[0].buy += 1;
        let wrong_price = crate::area_shop::Definition::new(&area, SUPPLIER, altered).unwrap();
        assert!(validate_sources(&[&wrong_price]).is_err());
        let elsewhere = crate::area_shop::Definition::new(&area, other, vec![offers[0]]).unwrap();
        assert!(validate_sources(&[&elsewhere]).is_err());
        assert!(validate_sources(&[&shop, &elsewhere]).is_err());
        assert!(validate_sources(&[&shop, &shop]).is_err());
    }
    #[test]
    fn progression_armor_rejects_missing_duplicate_unknown_and_unsupported_fields() {
        let first = SOURCE.lines().find(|s| s.starts_with("12449 ")).unwrap();
        for invalid in [
            SOURCE.replace("FFXI_PROGRESSION_ARMOR 1", "FFXI_PROGRESSION_ARMOR 2"),
            SOURCE.replace(first, ""),
            format!("{SOURCE}{first}\n"),
            SOURCE.replace(first, &format!("{first} MP+1")),
            SOURCE.replace(
                "12449 gear.progression.brass.cap 11 0010",
                "12449 gear.progression.brass.cap 11 1800",
            ),
            SOURCE.replace(
                "12449 gear.progression.brass.cap 11",
                "12449 gear.progression.brass.cap 76",
            ),
            SOURCE.replace("004b77e6 5 0 0 0 0 0 0 0", "004b77e6 5 0 0 0 0 0 0 100"),
        ] {
            assert!(parse(&invalid).is_err());
        }
    }
}
