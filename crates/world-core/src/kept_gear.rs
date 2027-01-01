//! re847: the story reward gear kept beside the save
//! (`inventory::Item::kept_beside`): Sprinter's Shoes, the Ashura Necklace,
//! the Ducal Guard's and Tavnazian Rings, the three Dawn rings and Apocalypse
//! Nigh's four earrings; the Assault point shops' 40 pieces of armour and
//! accessories (`crate::assault`) and the conquest guards' 54 pieces of
//! armour (`crate::conquest`); and weapons (below).
//!
//! `content/lsb/kept-gear.tsv` holds LandSandBoat's `item_equipment`,
//! `item_mods` and `item_usable` rows of them. They join the shared loadout
//! catalog (`loadout::all_armor`), so DEF and STR..CHR reach the existing
//! consumers; HP and MP raise the resource caps ([`resources`]). The other
//! modifiers (Accuracy, Haste, Store TP and the rest) and the conditional
//! ones are `crate::gear_mods`', which also lists those nothing reads. The
//! items' own uses (Sprinter's Shoes' 15 charges of Quickening, the rings'
//! teleports) stay listed in the table with no engine consumer. re848: the
//! Fullmetal Bullet is an ammo row (level 40, every job); LandSandBoat gives
//! it no weapon skill or damage, so no shot fires it
//! (`ranged_gear::shot_definition` refuses it), and its Allied Tags latent
//! has no consumer (no Campaign).
//!
//! Models: a drawn slot shows LandSandBoat's MId (Sprinter's Shoes: feet
//! 163), outside the item-model table so its identity and every baked
//! wardrobe's stay as they are (as `expansion_gear`); a wardrobe without the
//! model draws the body's own piece. Accessories are never drawn.
//!
//! An equipped kept item is written into the main save as an empty slot and
//! kept, with its equipment slot, in the `.extras` sidecar
//! (`world_host::extras`), as the bag stacks are; a kept main weapon in
//! its own entry there.
//!
//! Weapons: the Assault point shops' 15 weapons, 19 of Nyzul Isle's 20
//! Vigil weapons (the Inferno Claws is an item the save holds) and the
//! conquest guards' 40 weapons carry
//! LandSandBoat's `item_weapon` numbers (`content/lsb/kept-weapons.tsv`:
//! skill, damage, delay, hit count, weapon skill points, item level). A
//! melee weapon joins the shared weapon catalog (`equipment::all_weapons`,
//! [`weapon_catalog`]), so its damage and delay reach the swing
//! (`physical::weapon_damage`, `weapon_timing::cycle`), its skill the
//! swing's skill and the weapon skills ([`family`], `melee_skills::weapon`),
//! its job and level the main-hand rule (`equipment::allowed`); a one-handed
//! one may be held in Sub under Dual Wield (`dual_wield`), a two-handed one
//! ([`two_handed`]) clears Sub. A bow, crossbow, gun or returning throwing
//! weapon (Junior Musketeer's Chakram, as the boomerangs) joins the ranged
//! catalog (`ranged_gear::definition`, [`ranged_definition`]). A
//! hand-to-hand weapon's delay is LandSandBoat's whole delay less the 480
//! of the bare hands (the engine adds them back, as for the Inferno Claws).
//! The Storm Fife and the Royal Spearman's Horn (wind instruments) are held
//! in the ranged slot and play nothing (the Horn's CHR +3 counts as armour
//! attributes do; its March effect has no consumer). A weapon's drawn slot shows its MId when
//! the baked wardrobe holds that model
//! (`asset_cache::original_outfit::gear_candidates`; one baked before them
//! does not) and nothing otherwise. A Vigil weapon gathers weapon skill points and,
//! with all of them, gives its weapon skill while worn (ADDS_WEAPONSKILL;
//! `crate::weapon_points`).
use crate::{
    equipment::Weapon,
    gear_mods::Mod,
    inventory::{Bag, Item},
    jobs::Career,
    loadout::{Armor, Slot},
    melee_skills::Skill,
    ranged_gear::{Gear, Kind},
};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/kept-gear.tsv");
pub const WEAPON_SOURCE: &str = include_str!("../content/lsb/kept-weapons.tsv");

/// What a kept weapon is used as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Melee(Skill),
    Ranged(Kind),
    /// A string or wind instrument (LandSandBoat skills 41 and 42).
    Instrument,
}

/// One kept weapon's LandSandBoat `item_weapon` numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponRow {
    pub item: Item,
    pub name: &'static str,
    pub kind: Use,
    /// LandSandBoat's skill and subskill numbers.
    pub skill: u8,
    pub subskill: u8,
    pub damage_type: u8,
    /// The most hits a swing may land (1 but for a few drops).
    pub hit: u8,
    /// LandSandBoat's delay (a hand-to-hand weapon's holds the 480 of the
    /// bare hands).
    pub delay: u16,
    pub damage: u16,
    /// The weapon skill points Unlocking a Myth asks (0: none).
    pub wsp: u16,
    pub ilevel: u8,
}

pub(crate) fn melee_skill(n: u8) -> Option<Skill> {
    Some(match n {
        1 => Skill::HandToHand,
        2 => Skill::Dagger,
        3 => Skill::Sword,
        4 => Skill::GreatSword,
        5 => Skill::Axe,
        6 => Skill::GreatAxe,
        7 => Skill::Scythe,
        8 => Skill::Polearm,
        9 => Skill::Katana,
        10 => Skill::GreatKatana,
        11 => Skill::Club,
        12 => Skill::Staff,
        _ => return None,
    })
}

fn parse_weapons() -> Result<Vec<WeaponRow>, String> {
    let mut lines = WEAPON_SOURCE
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty());
    if lines.next()
        != Some("id\tname\tskill\tsubskill\tdamage_type\thit\tdelay\tdamage\twsp\tilevel")
    {
        return Err("Invalid kept weapon header".into());
    }
    let mut out: Vec<WeaponRow> = Vec::new();
    for line in lines {
        let f: Vec<&'static str> = line.split('\t').collect();
        if f.len() != 10 {
            return Err("Invalid kept weapon row".into());
        }
        let n = |i: usize| {
            f[i].parse::<u16>()
                .map_err(|_| format!("Invalid kept weapon number: {line}"))
        };
        let (skill, subskill) = (n(2)? as u8, n(3)? as u8);
        let kind = match (skill, subskill) {
            // Subskill 4: Royal Archer's Longbow (a longbow in the
            // ranged slot, as the bows the engine has).
            (25, 0 | 4) => Use::Ranged(Kind::Bow),
            // A returning throwing weapon (Junior Musketeer's Chakram), as
            // the engine's boomerangs.
            (27, 0) => Use::Ranged(Kind::Returning),
            (26, 0) => Use::Ranged(Kind::Crossbow),
            (26, 1) => Use::Ranged(Kind::Gun),
            (41 | 42, 0) => Use::Instrument,
            (s, 0) => Use::Melee(
                melee_skill(s).ok_or_else(|| format!("Unknown kept weapon skill: {line}"))?,
            ),
            _ => return Err(format!("Unknown kept weapon skill: {line}")),
        };
        let row = WeaponRow {
            item: Item::decode(u32::from(n(0)?))?,
            name: f[1],
            kind,
            skill,
            subskill,
            damage_type: n(4)? as u8,
            hit: n(5)? as u8,
            delay: n(6)?,
            damage: n(7)?,
            wsp: n(8)?,
            ilevel: n(9)? as u8,
        };
        // One hit a swing (no kept weapon strikes more); a hand-to-hand
        // delay holds the bare hands' 480.
        if !row.item.kept_beside()
            || row.hit != 1
            || row.delay == 0
            || row.kind != Use::Instrument && row.damage == 0
            || row.kind == Use::Melee(Skill::HandToHand)
                && row.delay <= crate::campaign_timing::BASE_HAND_TO_HAND_DELAY
            || out.iter().any(|r| r.item == row.item)
        {
            return Err(format!("Invalid kept weapon row {}", row.name));
        }
        out.push(row);
    }
    Ok(out)
}

/// Every kept weapon's numbers.
pub fn weapons() -> &'static [WeaponRow] {
    static DATA: OnceLock<Vec<WeaponRow>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut out = parse_weapons().expect("bundled kept weapon table");
        out.extend(crate::drop_gear::weapons().expect("bundled drop weapon table"));
        out
    })
}
/// The place of each item id in a table of rows, for the per-tick lookups.
type Index = std::collections::HashMap<u32, usize>;
fn index(items: impl Iterator<Item = Item>) -> Index {
    items.enumerate().map(|(at, i)| (i as u32, at)).collect()
}
pub fn weapon(item: Item) -> Option<&'static WeaponRow> {
    static AT: OnceLock<Index> = OnceLock::new();
    AT.get_or_init(|| index(weapons().iter().map(|w| w.item)))
        .get(&(item as u32))
        .map(|at| &weapons()[*at])
}
/// A kept melee weapon's skill.
pub fn family(item: Item) -> Option<Skill> {
    match weapon(item)?.kind {
        Use::Melee(skill) => Some(skill),
        _ => None,
    }
}
/// A kept two-handed melee weapon (LandSandBoat: the main slot only).
pub fn two_handed(item: Item) -> bool {
    family(item).is_some_and(two_handed_skill)
}
fn two_handed_skill(skill: Skill) -> bool {
    matches!(
        skill,
        Skill::HandToHand
            | Skill::GreatSword
            | Skill::GreatAxe
            | Skill::Scythe
            | Skill::Polearm
            | Skill::GreatKatana
            | Skill::Staff
    )
}
/// The kept melee weapons as the shared weapon catalog holds them.
pub fn weapon_catalog() -> &'static [Weapon] {
    static DATA: OnceLock<Vec<Weapon>> = OnceLock::new();
    DATA.get_or_init(|| {
        rows()
            .iter()
            .filter_map(|r| {
                let w = weapon(r.item)?;
                let Use::Melee(skill) = w.kind else {
                    return None;
                };
                Some(Weapon {
                    item: r.item,
                    level: r.level,
                    jobs: r.jobs,
                    damage: w.damage,
                    client_delay: if skill == Skill::HandToHand {
                        w.delay - crate::campaign_timing::BASE_HAND_TO_HAND_DELAY
                    } else {
                        w.delay
                    },
                })
            })
            .collect()
    })
}
/// A kept melee weapon of [`weapon_catalog`].
pub fn weapon_definition(item: Item) -> Option<&'static Weapon> {
    static AT: OnceLock<Index> = OnceLock::new();
    AT.get_or_init(|| index(weapon_catalog().iter().map(|g| g.item)))
        .get(&(item as u32))
        .map(|at| &weapon_catalog()[*at])
}
/// The kept bows and guns as the ranged catalog holds them.
pub fn ranged_catalog() -> &'static [Gear] {
    static DATA: OnceLock<Vec<Gear>> = OnceLock::new();
    DATA.get_or_init(|| {
        rows()
            .iter()
            .filter_map(|r| {
                let w = weapon(r.item)?;
                let Use::Ranged(kind) = w.kind else {
                    return None;
                };
                Some(Gear {
                    item: r.item,
                    level: r.level,
                    jobs: r.jobs,
                    damage: w.damage,
                    delay: w.delay,
                    stack: 1,
                    kind,
                    buy: 0,
                })
            })
            .collect()
    })
}
pub fn ranged_definition(item: Item) -> Option<&'static Gear> {
    static AT: OnceLock<Index> = OnceLock::new();
    AT.get_or_init(|| index(ranged_catalog().iter().map(|g| g.item)))
        .get(&(item as u32))
        .map(|at| &ranged_catalog()[*at])
}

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
    pub hp: i16,
    pub mp: i16,
    pub attributes: [i16; 7],
    /// LandSandBoat's `item_usable` charges and reuse (no engine consumer).
    pub uses: &'static str,
    pub other: &'static str,
    /// The `other` modifiers some rule reads (`crate::gear_mods`).
    pub mods: Vec<(Mod, i32)>,
}

impl Row {
    /// What the piece gives of a modifier, its latent bonuses aside.
    pub fn modifier(&self, m: Mod) -> i32 {
        self.mods.iter().find(|(n, _)| *n == m).map_or(0, |r| r.1)
    }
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
            hp: n(7)? as i16,
            mp: n(8)? as i16,
            attributes: std::array::from_fn(|i| f[9 + i].parse().unwrap_or(0)),
            uses: f[16],
            other: f[17],
            // A few rows say in words what a condition would give: none.
            mods: if f[17].starts_with("latent ") {
                Vec::new()
            } else {
                crate::gear_mods::parse(f[17])?
            },
        };
        // re848: ammunition (the Fullmetal Bullet) may be kept gear. The
        // weapon slots (main, sub, ranged) hold a kept weapon only, as its
        // use asks: a melee weapon the main hand (and Sub when one-handed),
        // a bow, gun or instrument the ranged slot.
        let main = 1 << Slot::Main as u8;
        let weapon_slots = match weapon(row.item).map(|w| w.kind) {
            None => 0,
            Some(Use::Melee(skill)) if two_handed_skill(skill) => main,
            Some(Use::Melee(_)) => main | 1 << Slot::Sub as u8,
            Some(Use::Ranged(_) | Use::Instrument) => 1 << Slot::Range as u8,
        };
        if !row.item.kept_beside()
            || !(1..=99).contains(&row.level)
            || row.slots == 0
            || row.slots & 0b0111 != weapon_slots
            || weapon_slots != 0 && row.slots != weapon_slots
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
    DATA.get_or_init(|| {
        let mut out = parse().expect("bundled kept gear table");
        out.extend(crate::drop_gear::rows().expect("bundled drop gear table"));
        out
    })
}
pub fn row(item: Item) -> Option<&'static Row> {
    static AT: OnceLock<Index> = OnceLock::new();
    AT.get_or_init(|| index(rows().iter().map(|r| r.item)))
        .get(&(item as u32))
        .map(|at| &rows()[*at])
}
/// A worn piece's HP, MP and modifiers: the kept gear's and the artifact
/// gear's (`crate::artifact_gear`), which a save keeps in the bag's own rows.
pub fn stat_row(item: Item) -> Option<&'static Row> {
    row(item).or_else(|| crate::artifact_gear::row(item))
}
pub fn is_gear(item: Item) -> bool {
    row(item).is_some()
}
/// The kept armour, accessories, ammunition and instrument (not a melee
/// weapon, bow or gun) as the shared loadout catalog holds them.
pub(crate) fn armor_catalog() -> &'static [Armor] {
    static DATA: OnceLock<Vec<Armor>> = OnceLock::new();
    DATA.get_or_init(|| {
        rows()
            .iter()
            .filter(|r| weapon(r.item).is_none_or(|w| w.kind == Use::Instrument))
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
    static AT: OnceLock<Index> = OnceLock::new();
    AT.get_or_init(|| index(armor_catalog().iter().map(|g| g.item)))
        .get(&(item as u32))
        .map(|at| &armor_catalog()[*at])
}
/// The equipped rows whose job and level the career meets.
pub fn worn(career: Career, bag: Bag) -> impl Iterator<Item = &'static Row> {
    let level = crate::melee_skills::career_level(career);
    let main = career.main();
    Slot::ALL.into_iter().filter_map(move |slot| {
        let item = bag.equipped(slot).filter(|i| bag.count(*i) > 0)?;
        let r = stat_row(item)?;
        (r.level <= level && main.is_some_and(|j| r.jobs & (1 << j as u8) != 0)).then_some(r)
    })
}
/// re848: the enmity percent of the equipped kept gear (equipping already
/// checks job and level; `Bag::reconcile_loadout` drops what no longer
/// fits). LandSandBoat clamps the total to -50..100.
pub fn enmity_percent(bag: Bag) -> i16 {
    Slot::ALL
        .into_iter()
        .filter_map(|slot| bag.equipped(slot).filter(|i| bag.count(*i) > 0))
        .filter_map(stat_row)
        .fold(0i16, |n, r| n + r.modifier(Mod::Enmity) as i16)
}
/// Gear HP and MP for the resource caps, before the conversions and the
/// percents ([`apply_resources`]).
pub fn resources(career: Career, bag: Bag) -> (i32, i32) {
    worn(career, bag).fold(
        (
            crate::gear_mods::total(career, bag, Mod::Hp),
            crate::gear_mods::total(career, bag, Mod::Mp),
        ),
        |(hp, mp), r| (hp + i32::from(r.hp), mp + i32::from(r.mp)),
    )
}
/// The worn kept gear's HP and MP on the caps, in LandSandBoat's order: the
/// flat amounts, what one converts into the other (never the last HP, never
/// for a job without MP), then the percents of the sum.
pub fn apply_resources(
    caps: crate::resources::Caps,
    career: Career,
    bag: Bag,
) -> crate::resources::Caps {
    use crate::{gear_mods::total, resources::MAX_RESOURCE};
    let most = i32::from(MAX_RESOURCE);
    let (hp, mp) = resources(career, bag);
    let mut hp = (i32::from(caps.hp) + hp).clamp(1, most);
    let mut mp = (i32::from(caps.mp) + mp).clamp(0, most);
    let to_mp = total(career, bag, Mod::HpToMp).clamp(0, hp - 1);
    if caps.mp > 0 {
        hp -= to_mp;
        mp += to_mp;
    }
    let to_hp = total(career, bag, Mod::MpToHp).clamp(0, mp);
    mp -= to_hp;
    hp += to_hp;
    let percent = |n: i32, m: Mod, least: i32| {
        (n * (100 + total(career, bag, m)).max(0) / 100).clamp(least, most) as u16
    };
    crate::resources::Caps {
        hp: percent(hp, Mod::HpPercent, 1),
        mp: percent(mp, Mod::MpPercent, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_holds_the_kept_reward_gear_with_lsb_stats() {
        // Twelve story rewards, the Assault shops' 40 pieces and 15
        // weapons, 19 Vigil weapons, the conquest guards' 54 pieces of
        // armour and 40 weapons, the 32 starter outfit pieces, belt and
        // rings and the Thief's Onion Knife (`crate::starter_outfit`).
        assert_eq!(rows().len(), 215 + crate::drop_gear::items().len());
        assert_eq!(parse_weapons().unwrap().len(), 77);
        let knife = weapon(Item::OnionKnife).unwrap();
        assert_eq!((knife.damage, knife.delay), (4, 205));
        assert_eq!(row(Item::OnionKnife).unwrap().level, 1);
        // The conquest gear: LandSandBoat's numbers.
        let bandana = row(Item::RoyalFootmansBandana).unwrap();
        assert_eq!(
            (bandana.level, bandana.slots, bandana.defense, bandana.model),
            (10, 1 << Slot::Head as u8, 5, 1)
        );
        assert_eq!(bandana.jobs, 2473969 << 1);
        let longbow = weapon(Item::RoyalArchersLongbow).unwrap();
        assert_eq!(
            (longbow.kind, longbow.damage, longbow.delay),
            (Use::Ranged(Kind::Bow), 24, 540)
        );
        let chakram = weapon(Item::JuniorMusketeersChakram).unwrap();
        assert_eq!(chakram.kind, Use::Ranged(Kind::Returning));
        assert_eq!(
            weapon(Item::RoyalSpearmansHorn).unwrap().kind,
            Use::Instrument
        );
        assert!(two_handed(Item::RoyalSpearmansSpear));
        assert!(!two_handed(Item::RoyalArchersSword));
        // Centurion's Scale Mail and the pieces of its set.
        for id in [12438, 12566, 12694, 12822, 12950] {
            assert_eq!(row(Item::decode(id).unwrap()).unwrap().model, 26);
        }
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
            (bullet.level, bullet.slots, bullet.mods.len()),
            (40, 1 << Slot::Ammo as u8, 0)
        );
        let gives = |item: Item, m: Mod| row(item).unwrap().modifier(m);
        assert_eq!(gives(Item::HollowEarring, Mod::Accuracy), 3);
        assert_eq!(gives(Item::HollowEarring, Mod::RangedAccuracy), 3);
        assert_eq!(gives(Item::HollowEarring, Mod::Attack), 0);
        assert_eq!(gives(Item::EtherealEarring, Mod::Attack), 5);
        assert_eq!(gives(Item::EtherealEarring, Mod::Evasion), 5);
        assert_eq!(gives(Item::SattvaRing, Mod::Enmity), 3);
        assert_eq!(gives(Item::TamasRing, Mod::Enmity), -3);
        assert_eq!(gives(Item::RajasRing, Mod::StoreTp), 5);
        // The Assault gear: LandSandBoat's job masks and stats.
        let kolluks = row(Item::AmirKolluks).unwrap();
        assert_eq!(
            (kolluks.level, kolluks.slots, kolluks.defense, kolluks.model),
            (72, 1 << Slot::Hands as u8, 21, 174)
        );
        assert_eq!(kolluks.jobs, 10433 << 1);
        assert_eq!(kolluks.modifier(Mod::Attack), 5);
        assert_eq!(gives(Item::PotentBelt, Mod::Accuracy), 8);
        assert_eq!(gives(Item::YigitTurban, Mod::Enmity), -5);
        assert_eq!(row(Item::StoicEarring).unwrap().hp, 20);
        for r in &parse().unwrap() {
            let assault = crate::assault::tables()
                .shop
                .iter()
                .any(|w| w.item == r.item as u16);
            let vigil = (1..=20).any(|job| crate::nyzul::weapon(job) == Some(r.item as u16));
            let conquest = crate::conquest::stock()
                .iter()
                .any(|o| o.item == r.item as u16);
            if assault || vigil || conquest {
                assert!(r.jobs != 0 && r.jobs & !0x7f_fffe == 0, "{}", r.name);
                // Every piece that shows carries its MId, accessories none.
                let shown = [Slot::Head, Slot::Body, Slot::Hands, Slot::Legs, Slot::Feet]
                    .iter()
                    .any(|s| r.slots & 1 << *s as u8 != 0);
                assert_eq!(
                    r.model != 0,
                    shown || weapon(r.item).is_some(),
                    "{}",
                    r.name
                );
            } else if r.item == Item::WhiteBelt {
                // The Monk's starter belt (LandSandBoat jobs 2).
                assert_eq!(r.jobs, 1 << crate::jobs::Job::Monk as u8);
            } else if r.item == Item::OnionKnife {
                // The Thief's starter knife: LandSandBoat's jobs, the
                // Thief among them, and its MId.
                assert_eq!(r.jobs, 474849 << 1);
                assert!(r.jobs & 1 << crate::jobs::Job::Thief as u8 != 0);
                assert_ne!(r.model, 0);
            } else {
                assert_eq!(r.jobs, 0x7f_fffe, "{}", r.name);
            }
            assert_eq!(
                weapon(r.item).is_some(),
                r.slots & 0b0111 != 0,
                "{}",
                r.name
            );
            match weapon(r.item).map(|w| w.kind) {
                Some(Use::Melee(_)) => {
                    assert!(crate::equipment::definition(r.item).is_some());
                    assert!(crate::loadout::definition(r.item).is_none());
                }
                Some(Use::Ranged(_)) => {
                    assert!(crate::ranged_gear::definition(r.item).is_some());
                    assert!(crate::loadout::definition(r.item).is_none());
                }
                _ => assert!(crate::loadout::definition(r.item).is_some()),
            }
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

    /// The kept weapons carry LandSandBoat's `item_weapon` numbers into
    /// the shared catalogs: skill, damage, delay (a hand-to-hand weapon's
    /// less the bare hands' 480), the slots it takes.
    #[test]
    fn the_kept_weapons_hold_lsb_weapon_numbers() {
        let axe = weapon(Item::SturdyAxe).unwrap();
        assert_eq!(
            (axe.kind, axe.damage, axe.delay, axe.hit, axe.wsp),
            (Use::Melee(Skill::GreatAxe), 87, 504, 1, 250)
        );
        let w = crate::equipment::definition(Item::SturdyAxe).unwrap();
        assert_eq!(
            (w.level, w.jobs, w.damage, w.client_delay),
            (75, 1 << 1, 87, 504)
        );
        assert!(two_handed(Item::SturdyAxe));
        assert!(crate::loadout::two_handed(Some(Item::SturdyAxe)));
        // Hand-to-hand: 576 = 480 + 96.
        let fists = crate::equipment::definition(Item::BurningFists).unwrap();
        assert_eq!((fists.damage, fists.client_delay), (16, 96));
        assert!(crate::midgame::is_hand_to_hand(Item::BurningFists));
        assert_eq!(
            crate::midgame::hand_bonus(Item::PahluwanPatas).map(|w| w.client_delay),
            Some(96)
        );
        // One-handed: Sub under Dual Wield.
        assert!(!two_handed(Item::SasukeKatana));
        assert!(crate::dual_wield::offhand_weapon(Item::SasukeKatana));
        assert!(!crate::dual_wield::offhand_weapon(Item::Hotarumaru));
        assert!(crate::midgame::staff(Item::ElderStaff));
        assert!(crate::midgame::club(Item::YigitBulawa));
        assert!(crate::midgame::dagger(Item::Khanjar));
        // A gun, a bow and the Storm Fife in the ranged slot.
        let gun = crate::ranged_gear::definition(Item::ImperialGun).unwrap();
        assert_eq!((gun.kind, gun.damage, gun.delay), (Kind::Gun, 40, 600));
        let bow = crate::ranged_gear::definition(Item::ImperialKaman).unwrap();
        assert_eq!((bow.kind, bow.damage, bow.delay), (Kind::Bow, 38, 360));
        assert_eq!(
            crate::ranged_gear::definition(Item::Quicksilver).map(|g| g.kind),
            Some(Kind::Gun)
        );
        assert_eq!(weapon(Item::StormFife).unwrap().kind, Use::Instrument);
        assert!(crate::ranged_gear::definition(Item::StormFife).is_none());
        assert!(crate::loadout::supports_slot(Slot::Range, Item::StormFife));
        assert!(!crate::loadout::supports_slot(Slot::Main, Item::StormFife));
        // Every Vigil weapon but the Inferno Claws (a saved item) is kept.
        for job in 1..=20 {
            let id = crate::nyzul::weapon(job).unwrap();
            let item = Item::decode(u32::from(id)).unwrap();
            assert_eq!(item.kept_beside(), item != Item::InfernoClaws, "{item:?}");
            assert!(
                crate::equipment::definition(item).is_some()
                    || crate::ranged_gear::definition(item).is_some(),
                "{item:?}"
            );
        }
        // Not in the wardrobe scope (their own MId, as the armour).
        let rows = crate::wardrobe::requirements().unwrap();
        assert!(!rows.iter().any(|r| is_gear(r.item)));
    }

    fn armed(job: crate::jobs::Job, level: u8, item: Item) -> (Career, Bag, bool) {
        let c = crate::trait_book::career_at(job, level);
        let mut bag = Bag::default();
        bag.enable_loadout(c, crate::journey::Journey::Available)
            .unwrap();
        assert!(bag.add(item, 1));
        let ok = bag.equip_slot(Slot::Main, Some(item), c);
        (c, bag, ok)
    }

    /// A kept weapon in the main hand: its damage, delay and skill make
    /// the swing; its job and level gate it; a two-handed one clears Sub.
    #[test]
    fn a_kept_weapon_swings_with_its_damage_delay_and_skill() {
        use crate::jobs::Job;
        let (c, bag, ok) = armed(Job::Warrior, 75, Item::SturdyAxe);
        assert!(ok);
        assert_eq!(bag.weapon, Some(Item::SturdyAxe));
        bag.validate(crate::journey::Journey::Available).unwrap();
        bag.loadout.validate(bag, c).unwrap();
        assert_eq!(crate::melee_skills::weapon(bag), Skill::GreatAxe);
        assert_eq!(
            crate::physical::weapon_damage(bag, 200),
            (87, 87 / 9, false)
        );
        assert_eq!(crate::weapon_timing::cycle(c, bag), 504);
        assert_eq!(crate::campaign_timing::hands(c, bag), 1);
        // A shield cannot join a two-handed weapon.
        let mut shielded = bag;
        assert!(shielded.add(Item::LauanShield, 1));
        assert!(!shielded.equip_slot(Slot::Sub, Some(Item::LauanShield), c));
        // The Imperial Bhuj (WAR, DRK, BST ... level 71) the same way.
        let (c, bag, ok) = armed(Job::Warrior, 75, Item::ImperialBhuj);
        assert!(ok);
        assert_eq!(crate::physical::weapon_damage(bag, 200).0, 93);
        assert_eq!(crate::weapon_timing::cycle(c, bag), 504);
        // Below its level, or another job: refused.
        assert!(!armed(Job::Warrior, 74, Item::SturdyAxe).2);
        assert!(!armed(Job::Monk, 75, Item::SturdyAxe).2);
        assert!(!armed(Job::Warrior, 70, Item::ImperialBhuj).2);
        // Hand-to-hand: the Burning Fists add their 16 to the bare hands'
        // damage and their 96 to the 480 delay (less Martial Arts).
        let (c, bag, ok) = armed(Job::Monk, 75, Item::BurningFists);
        assert!(ok);
        assert_eq!(crate::melee_skills::weapon(bag), Skill::HandToHand);
        assert_eq!(
            crate::physical::weapon_damage(bag, 200).0,
            3 + 200 * 11 / 100 + 16
        );
        assert_eq!(
            crate::weapon_timing::cycle(c, bag),
            480 + 96 - crate::campaign_timing::martial_arts_delay_reduction(c)
        );
        assert_eq!(crate::campaign_timing::hands(c, bag), 2);
    }

    /// A save holds the empty hand (the weapon rides beside it): the bag's
    /// split leaves the main hand empty, and a round whose swing of the
    /// weapon is pending is saved as the empty hand allows it.
    #[test]
    fn a_saved_round_fits_the_empty_hand_a_kept_weapon_leaves() {
        use crate::jobs::Job;
        let (c, bag, ok) = armed(Job::Warrior, 75, Item::SturdyAxe);
        assert!(ok);
        assert_eq!(bag.beside_weapon(), Some(Item::SturdyAxe));
        let (empty, kept) = bag.split_beside();
        assert_eq!(empty.weapon, None);
        assert!(kept.iter().any(|k| k.1 == Item::SturdyAxe));
        // `.extras` puts it back in hand (its main weapon entry): into the
        // empty hand of a bag holding it, for a career that may wield it.
        let journey = crate::journey::Journey::Available;
        let mut back = empty;
        back.merge_beside(&kept, journey);
        let mut low = back;
        assert!(!low.restore_beside_weapon(
            Item::SturdyAxe,
            crate::trait_book::career_at(Job::Warrior, 74),
            journey
        ));
        assert_eq!(low.weapon, None);
        // Not held: nothing.
        let mut without = empty;
        assert!(!without.restore_beside_weapon(Item::SturdyAxe, c, journey));
        assert!(back.restore_beside_weapon(Item::SturdyAxe, c, journey));
        assert_eq!(back, bag);
        assert!(!back.restore_beside_weapon(Item::SturdyAxe, c, journey));
        let rules = crate::progression::Progress::default();
        let damage = |b| crate::job_content::strike_damage(c, b, rules, crate::roles::Role::Medic);
        let mut round =
            crate::practice::Round::for_career(crate::practice::Opponent::Area(0x01064007), 1, c)
                .unwrap();
        let cycle = crate::weapon_timing::cycle(c, bag);
        assert!(round.attack_with_hands(damage(bag).unwrap(), cycle, 1));
        crate::weapon_timing::validate(&round, c, bag).unwrap();
        round.validate_loadout(damage(bag).unwrap()).unwrap();
        // As played, the round does not fit the empty hand ...
        assert!(crate::weapon_timing::validate(&round, c, empty).is_err());
        // ... as saved, it does.
        let saved = round.without_kept_weapon();
        assert_eq!((saved.player_swing, saved.cycle_ticks), (None, 60));
        crate::weapon_timing::validate(&saved, c, empty).unwrap();
        saved.validate_career(c).unwrap();
        saved.validate_loadout(damage(empty).unwrap()).unwrap();
        let bytes = crate::practice::Round::encode_saved(Some(saved));
        assert!(crate::practice::Round::decode_saved_with_definition(
            &bytes,
            100,
            true,
            true,
            true,
            saved.enemy_reference()
        )
        .is_ok());
    }

    /// A one-handed kept weapon goes into Sub under Dual Wield; the pair's
    /// delays sum less the trait.
    #[test]
    fn a_one_handed_kept_weapon_is_held_in_sub_under_dual_wield() {
        use crate::jobs::Job;
        let (c, mut bag, ok) = armed(Job::Ninja, 75, Item::SasukeKatana);
        assert!(ok);
        assert_eq!(crate::melee_skills::weapon(bag), Skill::Katana);
        assert!(bag.add(Item::Sayosamonji, 1));
        assert!(bag.equip_slot(Slot::Sub, Some(Item::Sayosamonji), c));
        bag.loadout.validate(bag, c).unwrap();
        assert_eq!(
            crate::dual_wield::paired(c, bag),
            Some((Item::SasukeKatana, Item::Sayosamonji))
        );
        let reduction = crate::dual_wield::reduction(c);
        assert_eq!(
            crate::dual_wield::cycle(c, bag),
            Some(((227u32 + 227) * u32::from(100 - reduction) / 100).clamp(
                u32::from(crate::dual_wield::MIN_CYCLE),
                u32::from(crate::dual_wield::MAX_CYCLE)
            ) as u16)
        );
        // A two-handed main clears Sub.
        assert!(bag.add(Item::Hotarumaru, 1));
        assert!(!bag.equip_slot(Slot::Sub, Some(Item::Hotarumaru), c));
    }

    /// The kept gun goes into the ranged slot for its jobs and level.
    #[test]
    fn a_kept_ranged_weapon_takes_the_ranged_slot() {
        use crate::jobs::Job;
        let c = crate::trait_book::career_at(Job::Ranger, 75);
        let mut bag = Bag::default();
        bag.enable_loadout(c, crate::journey::Journey::Available)
            .unwrap();
        assert!(bag.add(Item::ImperialGun, 1));
        assert!(bag.equip_slot(Slot::Range, Some(Item::ImperialGun), c));
        bag.loadout.validate(bag, c).unwrap();
        // It fires a bullet: its damage and delay in the shot.
        let bullet = crate::ranged_gear::catalog()
            .unwrap()
            .iter()
            .find(|g| g.kind == Kind::Bullet)
            .unwrap();
        let shot = crate::ranged_gear::shot_definition(Some(Item::ImperialGun), Some(bullet.item))
            .unwrap();
        assert_eq!(
            (shot.skill, shot.damage, shot.launcher_delay),
            (Skill::Marksmanship, 40 + bullet.damage, 600)
        );
        // Below its level: refused.
        let low = crate::trait_book::career_at(Job::Ranger, 70);
        let mut b = Bag::default();
        b.enable_loadout(low, crate::journey::Journey::Available)
            .unwrap();
        assert!(b.add(Item::ImperialGun, 1));
        assert!(!b.equip_slot(Slot::Range, Some(Item::ImperialGun), low));
        assert!(bag.add(Item::StormFife, 1));
        // The fife is a Bard's.
        assert!(!bag.equip_slot(Slot::Range, Some(Item::StormFife), c));
        let bard = crate::trait_book::career_at(Job::Bard, 75);
        let mut bag = Bag::default();
        bag.enable_loadout(bard, crate::journey::Journey::Available)
            .unwrap();
        assert!(bag.add(Item::StormFife, 1));
        assert!(bag.equip_slot(Slot::Range, Some(Item::StormFife), bard));
    }
}
