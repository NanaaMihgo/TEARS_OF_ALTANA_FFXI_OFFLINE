//! Native PUP item identities with explicit authored sources, prices and DEF.
//! Animators and oils occupy Range/Ammo but are never ordinary projectiles.
use crate::{
    artifact_chains::Piece,
    inventory::{Bag, Item},
    jobs::{Career, Job},
    loadout::{Armor, Slot},
    puppetmaster_rewards::{Book, Component},
    storage::Storage,
};
use std::sync::OnceLock;
pub const ARTIFACT_SOURCE: &str = include_str!("../content/campaign/puppetmaster-rewards.txt");
pub const GEAR_SOURCE: &str = include_str!("../content/campaign/puppetmaster-gear.txt");
pub const SUPPLY_SOURCE: &str = include_str!("../content/campaign/puppetmaster-supply.txt");
pub const JOB_MASK: u32 = 1 << Job::Puppetmaster as u8;
pub const SUPPLIER: u32 = 0x010e6080;
pub const STATION: u32 = 0x010e6061;
pub const SUPPLIER_AREA: u16 = 230;
pub const ATTACHMENT_IDS: [u16; 54] = [
    2238, 2239, 2240, 2241, 2242, 2243, 2244, 2245, 2246, 2247, 2248, 2249, 2250, 2251, 2252, 2253,
    2254, 2255, 2256, 2257, 2258, 2259, 2260, 2261, 2262, 2263, 2264, 2265, 2266, 2267, 2268, 2269,
    2322, 2323, 2324, 2325, 2326, 2327, 2328, 2329, 2347, 2348, 2349, 2350, 2351, 2352, 2353, 2354,
    2409, 2410, 2411, 2412, 2413, 2414,
];
pub fn attachment_index(id: u16) -> Option<usize> {
    ATTACHMENT_IDS.iter().position(|n| *n == id)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Animator {
    pub level: u8,
    pub jobs: u32,
}
pub fn animator(item: Item) -> Option<Animator> {
    match item as u32 {
        17859 => Some(Animator {
            level: 1,
            jobs: 0x7ffffe,
        }),
        17858 => Some(Animator {
            level: 40,
            jobs: JOB_MASK,
        }),
        17857 => Some(Animator {
            level: 71,
            jobs: JOB_MASK,
        }),
        _ => None,
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Oil {
    pub level: u8,
    pub regen: u16,
    pub duration: u32,
}
/// Authored regen per180-tick pulse, duration5400ticks; no initial heal.
pub fn oil(item: Item) -> Option<Oil> {
    match item as u32 {
        18731 => Some(Oil {
            level: 15,
            regen: 10,
            duration: 5400,
        }),
        18732 => Some(Oil {
            level: 30,
            regen: 20,
            duration: 5400,
        }),
        18733 => Some(Oil {
            level: 50,
            regen: 30,
            duration: 5400,
        }),
        _ => None,
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupplyKind {
    Animator,
    Oil,
    Attachment,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Supply {
    pub item: Item,
    pub level: u8,
    pub jobs: u32,
    pub price: u32,
    pub stack: u16,
    pub kind: SupplyKind,
}
pub fn supplies() -> &'static [Supply] {
    static DATA: OnceLock<Vec<Supply>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut rows = vec![
            Supply {
                item: Item::decode(17859).expect("Animator"),
                level: 1,
                jobs: 0x7ffffe,
                price: 10000,
                stack: 1,
                kind: SupplyKind::Animator,
            },
            Supply {
                item: Item::decode(17857).expect("Animator+1"),
                level: 71,
                jobs: JOB_MASK,
                price: 40000,
                stack: 1,
                kind: SupplyKind::Animator,
            },
        ];
        for (id, level, price) in [(18731, 15, 100), (18732, 30, 300), (18733, 50, 600)] {
            rows.push(Supply {
                item: Item::decode(id).expect("native oil"),
                level,
                jobs: JOB_MASK,
                price,
                stack: 12,
                kind: SupplyKind::Oil,
            });
        }
        for (i, id) in ATTACHMENT_IDS.into_iter().enumerate() {
            rows.push(Supply {
                item: Item::decode(u32::from(id)).expect("native attachment"),
                level: 1,
                jobs: JOB_MASK,
                price: 1000 + i as u32 * 100,
                stack: 1,
                kind: SupplyKind::Attachment,
            });
        }
        rows
    })
}
pub fn supply(item: Item) -> Option<&'static Supply> {
    supplies().iter().find(|r| r.item == item)
}
pub fn supports_slot(slot: Slot, item: Item) -> bool {
    if animator(item).is_some() {
        slot == Slot::Range
    } else {
        oil(item).is_some() && slot == Slot::Ammo
    }
}
pub fn allowed(c: Career, slot: Slot, item: Item) -> bool {
    let (level, jobs) = if let Some(a) = animator(item) {
        (a.level, a.jobs)
    } else if let Some(o) = oil(item) {
        (o.level, JOB_MASK)
    } else {
        return false;
    };
    supports_slot(slot, item)
        && c.main().is_some_and(|j| {
            jobs & (1 << j as u8) != 0
                && crate::job_content::rules_for(c)
                    .and_then(|r| c.progress(j, r))
                    .is_ok_and(|p| p.level >= level)
        })
}
pub fn allowed_supply(c: Career, item: Item) -> bool {
    supply(item).is_some_and(|s| {
        c.main() == Some(Job::Puppetmaster) && crate::melee_skills::career_level(c) >= s.level
    })
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub piece: Piece,
    pub item: Item,
    pub native_item: u32,
    pub level: u8,
    pub quest_level: u8,
    pub area: u16,
    pub actor: u32,
    pub source: &'static str,
    pub defense: u16,
    pub price: u32,
    pub slot: Slot,
}
pub fn tables() -> &'static [Step] {
    static DATA: OnceLock<Vec<Step>> = OnceLock::new();
    DATA.get_or_init(|| {
        [
            (
                Piece::Weapon,
                17858,
                17858,
                40,
                40,
                162,
                0x010a2007,
                "Demon Knight",
                0,
                0,
                Slot::Range,
            ),
            (
                Piece::Head,
                40159,
                15267,
                60,
                50,
                162,
                0x010a20bf,
                "Demon Knight",
                20,
                0,
                Slot::Head,
            ),
            (
                Piece::Body,
                40160,
                14523,
                58,
                58,
                230,
                SUPPLIER,
                "Valeriano",
                35,
                20000,
                Slot::Body,
            ),
            (
                Piece::Hands,
                40161,
                14930,
                56,
                56,
                230,
                SUPPLIER,
                "Valeriano",
                14,
                16000,
                Slot::Hands,
            ),
            (
                Piece::Legs,
                40162,
                15602,
                52,
                50,
                195,
                0x010c3059,
                "Lich",
                25,
                0,
                Slot::Legs,
            ),
            (
                Piece::Feet,
                40163,
                15686,
                54,
                54,
                230,
                SUPPLIER,
                "Valeriano",
                11,
                12000,
                Slot::Feet,
            ),
        ]
        .into_iter()
        .map(
            |(
                piece,
                id,
                native_item,
                level,
                quest_level,
                area,
                actor,
                source,
                defense,
                price,
                slot,
            )| Step {
                piece,
                item: Item::decode(id).expect("PUP artifact"),
                native_item,
                level,
                quest_level,
                area,
                actor,
                source,
                defense,
                price,
                slot,
            },
        )
        .collect()
    })
}
pub fn step(p: Piece) -> &'static Step {
    &tables()[p as usize - 1]
}
pub fn armor_catalog() -> &'static [Armor] {
    static DATA: OnceLock<Vec<Armor>> = OnceLock::new();
    DATA.get_or_init(|| {
        tables()
            .iter()
            .filter(|r| r.piece.is_armor())
            .map(|r| Armor {
                item: r.item,
                revision: 1,
                key: format!("gear.artifact.pup.{}", r.piece.key()),
                level: r.level,
                slots: 1 << r.slot as u8,
                jobs: JOB_MASK,
                defense: r.defense,
                modifiers: [0; 7],
                buy: 0,
                sell: 0,
            })
            .map(crate::artifact_gear::armor)
            .collect()
    })
}
pub fn armor_definition(item: Item) -> Option<&'static Armor> {
    armor_catalog().iter().find(|r| r.item == item)
}
pub fn next(book: Book) -> Option<&'static Step> {
    tables()
        .iter()
        .filter(|r| !book.claimed(r.piece))
        .min_by_key(|r| r.level)
}
pub fn component_actor(c: Component) -> u32 {
    if c == Component::Starter {
        STATION
    } else {
        SUPPLIER
    }
}
pub fn owned(bag: Bag, storage: Storage) -> bool {
    tables()
        .iter()
        .map(|r| r.item)
        .chain(supplies().iter().map(|r| r.item))
        .chain(std::iter::once(Item::decode(2333).expect("PUP testimony")))
        .any(|i| bag.count(i) > 0 || storage.count(i) > 0)
}
/// Positive native H2H permission added without changing the frozen paid row.
pub fn registered_jobs(item: Item, original: u32) -> u32 {
    original
        | if item == Item::TerminalCesti && original == 0xc6 {
            JOB_MASK
        } else {
            0
        }
}
pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            ARTIFACT_SOURCE.as_bytes(),
            GEAR_SOURCE.as_bytes(),
            SUPPLY_SOURCE.as_bytes(),
            &ATTACHMENT_IDS
                .into_iter()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>(),
        ]
        .concat(),
    )
}
pub fn validate_definition() -> Result<(), String> {
    crate::puppetmaster_rewards::validate_definition()?;
    let gear: Vec<_> = GEAR_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if gear.len() != 10
        || gear[0] != "FFXI_PUPPETMASTER_GEAR 1"
        || gear[1] != "animator 17859 1 007ffffe range"
        || gear[2] != "animator 17858 40 00040000 range"
        || gear[3] != "animator 17857 71 00040000 range"
        || gear[9]
            != "policy animator-nonprojectile zero-combat-damage no-resale no-hidden-artifact-effects"
    {
        return Err("Unknown Puppetmaster gear policy".into());
    }
    for (r, line) in tables()
        .iter()
        .filter(|r| r.piece.is_armor())
        .zip(&gear[4..9])
    {
        if *line
            != format!(
                "armor {} {} {} {:04x} {JOB_MASK:08x} {}",
                crate::artifact_gear::former_id(r.item),
                r.native_item,
                r.level,
                1u16 << r.slot as u8,
                r.defense
            )
        {
            return Err("Puppetmaster artifact metadata mismatch".into());
        }
    }
    let lines: Vec<_> = ARTIFACT_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if lines.len() != 16
        || lines[0] != "FFXI_PUPPETMASTER_REWARDS 1"
        || lines[1] != "station 230 0x010e6061 Endracion"
        || lines[2] != "supplier 230 0x010e6080 Valeriano"
        || lines[15]
            != "policy paid-starter-source no-decode-grants three-post-accept-victories return-before-reward no-coffers no-free-items"
    {
        return Err("Unknown Puppetmaster reward sources".into());
    }
    for (c, line) in Component::ALL.into_iter().zip(&lines[3..9]) {
        if *line
            != format!(
                "component {} {} {} {}",
                c.key(),
                c.level(),
                c.price(),
                if c == Component::Starter {
                    "station"
                } else {
                    "supplier"
                }
            )
        {
            return Err("Puppetmaster assembly source mismatch".into());
        }
    }
    for (p, line) in [Piece::Weapon, Piece::Legs, Piece::Head]
        .into_iter()
        .zip(&lines[9..12])
    {
        let r = step(p);
        if *line
            != format!(
                "quest {} {} {} {} 0x{:08x} {} return-Endracion",
                p.key(),
                r.quest_level,
                crate::artifact_gear::former_id(r.item),
                r.area,
                r.actor,
                r.source.replace(' ', "_")
            )
        {
            return Err("Puppetmaster quest source mismatch".into());
        }
    }
    for (p, line) in [Piece::Feet, Piece::Hands, Piece::Body]
        .into_iter()
        .zip(&lines[12..15])
    {
        let r = step(p);
        if *line
            != format!(
                "commission {} {} {} {} Valeriano requires-blues-accepted",
                p.key(),
                r.level,
                crate::artifact_gear::former_id(r.item),
                r.price
            )
        {
            return Err("Puppetmaster commission mismatch".into());
        }
    }
    let supply_lines: Vec<_> = SUPPLY_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if supply_lines
        != [
            "FFXI_PUPPETMASTER_SUPPLY 1",
            "supplier 230 0x010e6080 Valeriano",
            "animator 17859 1 10000 replacement-requires-earned-starter",
            "animator 17857 71 40000 requires-three-artifact-quests",
            "oil 18731 15 100 12 10 5400",
            "oil 18732 30 300 12 20 5400",
            "oil 18733 50 600 12 30 5400",
            "attachments 54 ascending-native-bag-ids price1000-plus-index100 stack1 learned-on-consumption",
            "policy nonprojectile-oil regen-only pulse180ticks no-resale no-free-learning candidates-not-complete-era-census",
        ]
    {
        return Err("Unknown Puppetmaster supply policy".into());
    }
    if supplies().len() != 59 || ATTACHMENT_IDS.windows(2).any(|w| w[0] >= w[1]) {
        return Err("Invalid Puppetmaster attachment census".into());
    }
    Ok(())
}
pub fn validate_runtime() -> Result<(), String> {
    validate_definition()?;
    let enemies = crate::enemies::builtin()?;
    for p in [Piece::Weapon, Piece::Legs, Piece::Head] {
        let r = step(p);
        if !crate::landscapes::VERIFIED.iter().any(|a| a.area == r.area) {
            return Err("Puppetmaster quest source is not in the verified catalog".into());
        }
        enemies.actor(r.actor)?;
    }
    if crate::gear_extensions::identity() != crate::martial_gear_access::FROZEN_GEAR_IDENTITY {
        return Err("Puppetmaster gear requires unchanged prior supply".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_nonprojectile_equipment_and_native_mappings_are_disjoint() {
        validate_runtime().unwrap();
        assert_eq!(supplies().len(), 59);
        for id in [17859, 17858, 17857, 18731, 18732, 18733] {
            let i = Item::decode(id).unwrap();
            assert!(crate::ranged_gear::definition(i).is_none());
            assert!(crate::equipment::definition(i).is_none());
            assert!(supports_slot(
                if id < 18000 { Slot::Range } else { Slot::Ammo },
                i
            ));
        }
        assert_eq!(step(Piece::Weapon).slot, Slot::Range);
        assert_eq!(step(Piece::Head).native_item, 15267);
        assert_eq!(armor_catalog().len(), 5);
        for a in armor_catalog() {
            assert_eq!(a.jobs, JOB_MASK);
            assert_eq!(a.sell, 0);
        }
    }
}
