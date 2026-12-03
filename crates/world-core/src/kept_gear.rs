//! re847: the story reward gear kept beside the save
//! (`inventory::Item::kept_beside`): Sprinter's Shoes, the Ashura Necklace,
//! the Ducal Guard's and Tavnazian Rings, the three Dawn rings and Apocalypse
//! Nigh's four earrings; and the Assault point shops' 40 pieces of armour
//! and accessories (`crate::assault`), not drawn (model 0).
//!
//! `content/lsb/kept-gear.tsv` holds LandSandBoat's `item_equipment`,
//! `item_mods` and `item_usable` rows of them. They join the shared loadout
//! catalog (`loadout::all_armor`), so DEF and STR..CHR reach the existing
//! consumers; HP and MP raise the resource caps ([`resources`]). re848:
//! Accuracy, Ranged Accuracy, Attack and Evasion reach the player's melee
//! and ranged fighters ([`bonus`]: `physical::player`,
//! `ranged_combat`), Enmity the equipped-gear enmity scale
//! (`equipment_mods::scale_enmity`, LandSandBoat's percent reading of the
//! modifier). The other modifiers (Store TP, Subtle Blow, magic defense,
//! Magic Burst, MP healing, spell interruption, Conserve MP, enspell
//! damage, damage to MP) and the items' own uses (Sprinter's Shoes' 15
//! charges of Quickening, the rings' teleports) stay listed in the table
//! with no engine consumer. re848: the Fullmetal Bullet is an ammo row
//! (level 40, every job); LandSandBoat gives it no weapon skill or damage,
//! so no shot fires it (`ranged_gear::shot_definition` refuses it), and its
//! Allied Tags latent has no consumer (no Campaign).
//!
//! Models: a drawn slot shows LandSandBoat's MId (Sprinter's Shoes: feet
//! 163), outside the item-model table so its identity and every baked
//! wardrobe's stay as they are (as `expansion_gear`); a wardrobe without the
//! model draws the body's own piece. Accessories are never drawn.
//!
//! An equipped kept item is written into the main save as an empty slot and
//! kept, with its equipment slot, in the `.extras` sidecar
//! (`world_host::extras`), as the bag stacks are.
use crate::{
    inventory::{Bag, Item},
    jobs::Career,
    loadout::{Armor, Slot},
};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/kept-gear.tsv");

#[derive(Clone, Debug)]
pub struct Row {
    pub item: Item,
    pub name: &'static str,
    pub level: u8,
    /// The engine's job bits (`1 << job`).
    pub jobs: u32,
    pub slots: u16,
    /// The slot gear table ordinal the client draws (LandSandBoat MId).
    pub model: u16,
    pub defense: u16,
    pub hp: u16,
    pub mp: u16,
    pub attributes: [i16; 7],
    /// LandSandBoat's `item_usable` charges and reuse (no engine consumer).
    pub uses: &'static str,
    pub other: &'static str,
    /// re848: the `other` modifiers the engine consumes.
    pub bonus: Bonus,
}

/// re848: the kept gear modifiers with an engine consumer (LandSandBoat's
/// `item_mods` names ACC, RACC, ATT, EVA, ENMITY).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bonus {
    pub accuracy: i16,
    pub ranged_accuracy: i16,
    pub attack: i16,
    pub evasion: i16,
    /// Percent added to the enmity a hit or heal makes.
    pub enmity: i16,
}
impl Bonus {
    fn add(self, o: Self) -> Self {
        Self {
            accuracy: self.accuracy.saturating_add(o.accuracy),
            ranged_accuracy: self.ranged_accuracy.saturating_add(o.ranged_accuracy),
            attack: self.attack.saturating_add(o.attack),
            evasion: self.evasion.saturating_add(o.evasion),
            enmity: self.enmity.saturating_add(o.enmity),
        }
    }
}

fn parse_bonus(other: &str) -> Result<Bonus, String> {
    let mut b = Bonus::default();
    if other == "-" || other.starts_with("latent ") {
        return Ok(b);
    }
    for part in other.split(", ") {
        let (name, value) = part
            .rsplit_once(' ')
            .ok_or_else(|| format!("Invalid kept gear modifier {part}"))?;
        let value: i16 = value
            .parse()
            .map_err(|_| format!("Invalid kept gear modifier {part}"))?;
        match name {
            "ACC" => b.accuracy = value,
            "RACC" => b.ranged_accuracy = value,
            "ATT" => b.attack = value,
            "EVA" => b.evasion = value,
            "ENMITY" => b.enmity = value,
            _ => {}
        }
    }
    Ok(b)
}

/// re848: a signed bonus applied to an unsigned stat.
pub fn apply(stat: u16, bonus: i16) -> u16 {
    (i32::from(stat) + i32::from(bonus)).clamp(0, i32::from(u16::MAX)) as u16
}

fn parse() -> Result<Vec<Row>, String> {
    let mut lines = SOURCE
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty());
    if lines.next()
        != Some("id\tname\tlevel\tjobs\tslot\tmodel\tdef\thp\tmp\tstr\tdex\tvit\tagi\tint\tmnd\tchr\tuse\tother")
    {
        return Err("Invalid kept gear header".into());
    }
    let mut out: Vec<Row> = Vec::new();
    for line in lines {
        let f: Vec<&'static str> = line.split('\t').collect();
        if f.len() != 18 {
            return Err("Invalid kept gear row".into());
        }
        let n = |i: usize| {
            f[i].parse::<i64>()
                .map_err(|_| format!("Invalid kept gear number: {line}"))
        };
        let row = Row {
            item: Item::decode(n(0)? as u32)?,
            name: f[1],
            level: n(2)? as u8,
            jobs: (n(3)? as u32) << 1,
            slots: n(4)? as u16,
            model: n(5)? as u16,
            defense: n(6)? as u16,
            hp: n(7)? as u16,
            mp: n(8)? as u16,
            attributes: std::array::from_fn(|i| f[9 + i].parse().unwrap_or(0)),
            uses: f[16],
            other: f[17],
            bonus: parse_bonus(f[17])?,
        };
        // re848: ammunition (the Fullmetal Bullet) may be kept gear; the
        // weapon slots (main, sub, ranged) may not.
        if !row.item.kept_beside()
            || !(1..=99).contains(&row.level)
            || row.slots == 0
            || row.slots & 0b0111 != 0
            || row.slots & (1 << Slot::Ammo as u8) != 0 && row.slots != 1 << Slot::Ammo as u8
            || row.jobs & !0x7f_fffe != 0
            || out.iter().any(|r| r.item == row.item)
        {
            return Err(format!("Invalid kept gear row {}", row.name));
        }
        out.push(row);
    }
    Ok(out)
}

pub fn rows() -> &'static [Row] {
    static DATA: OnceLock<Vec<Row>> = OnceLock::new();
    DATA.get_or_init(|| parse().expect("bundled kept gear table"))
}
pub fn row(item: Item) -> Option<&'static Row> {
    rows().iter().find(|r| r.item == item)
}
pub fn is_gear(item: Item) -> bool {
    row(item).is_some()
}
pub(crate) fn armor_catalog() -> &'static [Armor] {
    static DATA: OnceLock<Vec<Armor>> = OnceLock::new();
    DATA.get_or_init(|| {
        rows()
            .iter()
            .map(|r| Armor {
                item: r.item,
                revision: 1,
                key: format!("gear.kept.{}", r.name),
                level: r.level,
                slots: r.slots,
                jobs: r.jobs,
                defense: r.defense,
                modifiers: r.attributes,
                buy: 0,
                sell: 0,
            })
            .collect()
    })
}
pub(crate) fn armor_definition(item: Item) -> Option<&'static Armor> {
    armor_catalog().iter().find(|a| a.item == item)
}
/// The equipped rows whose job and level the career meets.
pub fn worn(career: Career, bag: Bag) -> impl Iterator<Item = &'static Row> {
    let level = crate::melee_skills::career_level(career);
    let main = career.main();
    Slot::ALL.into_iter().filter_map(move |slot| {
        let item = bag.equipped(slot).filter(|i| bag.count(*i) > 0)?;
        let r = row(item)?;
        (r.level <= level && main.is_some_and(|j| r.jobs & (1 << j as u8) != 0)).then_some(r)
    })
}
/// re848: the consumed modifiers of the worn kept gear.
pub fn bonus(career: Career, bag: Bag) -> Bonus {
    worn(career, bag).fold(Bonus::default(), |b, r| b.add(r.bonus))
}
/// re848: the enmity percent of the equipped kept gear (equipping already
/// checks job and level; `Bag::reconcile_loadout` drops what no longer
/// fits). LandSandBoat clamps the total to -50..100.
pub fn enmity_percent(bag: Bag) -> i16 {
    Slot::ALL
        .into_iter()
        .filter_map(|slot| bag.equipped(slot).filter(|i| bag.count(*i) > 0))
        .filter_map(row)
        .fold(0i16, |n, r| n.saturating_add(r.bonus.enmity))
}
/// Gear HP and MP for the resource caps.
pub fn resources(career: Career, bag: Bag) -> (u16, u16) {
    worn(career, bag).fold((0, 0), |(hp, mp), r| {
        (hp.saturating_add(r.hp), mp.saturating_add(r.mp))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_holds_the_kept_reward_gear_with_lsb_stats() {
        // Twelve story rewards and the Assault shops' 40 pieces.
        assert_eq!(rows().len(), 52);
        let shoes = row(Item::SprintersShoes).unwrap();
        assert_eq!(
            (shoes.level, shoes.slots, shoes.model, shoes.defense),
            (1, 1 << Slot::Feet as u8, 163, 1)
        );
        let ashura = row(Item::AshuraNecklace).unwrap();
        assert_eq!(
            (ashura.level, ashura.slots, ashura.attributes),
            (54, 1 << Slot::Neck as u8, [1, 1, 1, 1, 0, 0, 0])
        );
        let sattva = row(Item::SattvaRing).unwrap();
        assert_eq!(
            (sattva.hp, sattva.slots),
            (15, 0b11 << Slot::RingLeft as u8)
        );
        assert_eq!(row(Item::MagneticEarring).unwrap().mp, 20);
        assert_eq!(
            row(Item::EtherealEarring).unwrap().slots,
            0b11 << Slot::EarLeft as u8
        );
        let bullet = row(Item::FullmetalBullet).unwrap();
        assert_eq!(
            (bullet.level, bullet.slots, bullet.bonus),
            (40, 1 << Slot::Ammo as u8, Bonus::default())
        );
        assert_eq!(
            row(Item::HollowEarring).unwrap().bonus,
            Bonus {
                accuracy: 3,
                ranged_accuracy: 3,
                ..Bonus::default()
            }
        );
        assert_eq!(
            row(Item::EtherealEarring).unwrap().bonus,
            Bonus {
                attack: 5,
                evasion: 5,
                ..Bonus::default()
            }
        );
        assert_eq!(row(Item::SattvaRing).unwrap().bonus.enmity, 3);
        assert_eq!(row(Item::TamasRing).unwrap().bonus.enmity, -3);
        assert_eq!(row(Item::RajasRing).unwrap().bonus, Bonus::default());
        // The Assault gear: LandSandBoat's job masks and stats; not drawn.
        let kolluks = row(Item::AmirKolluks).unwrap();
        assert_eq!(
            (kolluks.level, kolluks.slots, kolluks.defense, kolluks.model),
            (72, 1 << Slot::Hands as u8, 21, 0)
        );
        assert_eq!(kolluks.jobs, 10433 << 1);
        assert_eq!(kolluks.bonus.attack, 5);
        assert_eq!(row(Item::PotentBelt).unwrap().bonus.accuracy, 8);
        assert_eq!(row(Item::YigitTurban).unwrap().bonus.enmity, -5);
        assert_eq!(row(Item::StoicEarring).unwrap().hp, 20);
        for r in rows() {
            if r.item.kept_beside()
                && crate::assault::tables()
                    .shop
                    .iter()
                    .any(|w| w.item == r.item as u16)
            {
                assert!(r.jobs != 0 && r.jobs & !0x7f_fffe == 0, "{}", r.name);
                assert_eq!(r.model, 0, "{}", r.name);
            } else {
                assert_eq!(r.jobs, 0x7f_fffe, "{}", r.name);
            }
            assert!(crate::loadout::definition(r.item).is_some());
            for slot in Slot::ALL {
                assert_eq!(
                    crate::loadout::supports_slot(slot, r.item),
                    r.slots & (1 << slot as u8) != 0
                );
            }
        }
        assert!(!is_gear(Item::HiElixir) && !is_gear(Item::StarGlobe));
    }

    /// re848: the Fullmetal Bullet goes into the ammo slot from the bag,
    /// but no launcher fires it (LandSandBoat: no weapon skill, DMG 0).
    #[test]
    fn the_fullmetal_bullet_is_ammo_no_shot_fires() {
        assert_eq!(
            crate::authority::item_use_command(Item::FullmetalBullet),
            Some(crate::authority::Command::EquipSlot {
                slot: Slot::Ammo,
                item: Some(Item::FullmetalBullet)
            })
        );
        assert!(crate::loadout::supports_slot(
            Slot::Ammo,
            Item::FullmetalBullet
        ));
        assert!(crate::ranged_gear::definition(Item::FullmetalBullet).is_none());
        assert!(crate::ranged_gear::shot_definition(None, Some(Item::FullmetalBullet)).is_err());
        let gun = crate::ranged_gear::catalog()
            .unwrap()
            .iter()
            .find(|g| g.kind == crate::ranged_gear::Kind::Gun)
            .unwrap()
            .item;
        assert!(
            crate::ranged_gear::shot_definition(Some(gun), Some(Item::FullmetalBullet)).is_err()
        );
    }

    /// re848: Sattva's +3 and Tamas's -3 enmity scale the equipped-gear
    /// enmity a hit or heal makes.
    #[test]
    fn the_dawn_rings_scale_enmity() {
        let mut bag = Bag::default();
        assert!(bag.add(Item::SattvaRing, 1));
        bag.loadout.set(Slot::RingLeft, Some(Item::SattvaRing));
        assert_eq!(enmity_percent(bag), 3);
        assert_eq!(crate::equipment_mods::scale_enmity(1000, bag), 1030);
        let mut bag = Bag::default();
        assert!(bag.add(Item::TamasRing, 1));
        bag.loadout.set(Slot::RingRight, Some(Item::TamasRing));
        assert_eq!(crate::equipment_mods::scale_enmity(1000, bag), 970);
        assert_eq!(
            crate::equipment_mods::scale_enmity(1000, Bag::default()),
            1000
        );
    }
}
