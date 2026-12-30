//! Bounded, paid equipment breadth for the level-75 campaign. All new rows are
//! explicitly authored offline placeholders. The existing owned catalogs, item
//! identities, prices and save records remain unchanged.
use crate::{
    area::{Definition as Area, Role},
    area_shop::{Definition as Shop, Offer},
    equipment::Weapon,
    inventory::Item,
    jobs::Job,
    loadout::{Armor, Slot},
    melee_skills::Skill,
    ranged_gear::{Gear, Kind as RangedKind},
};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/gear-extensions.txt");
pub const ITEM_BASE: u32 = 40_048;
pub const COUNT: usize = 47;
pub const ITEM_END: u32 = ITEM_BASE + COUNT as u32 - 1;
pub const WEAPON_SUPPLIER: u32 = 17_776_714;
pub const ARMOR_SUPPLIER: u32 = 17_793_038;
pub const SUPPLIERS: [(u32, u16, &str); 2] = [
    (WEAPON_SUPPLIER, 244, "Coumuna"),
    (ARMOR_SUPPLIER, 248, "Graegham"),
];
pub const AVAILABLE_JOBS: [Job; 7] = [
    Job::Warrior,
    Job::Monk,
    Job::WhiteMage,
    Job::BlackMage,
    Job::RedMage,
    Job::Thief,
    Job::Paladin,
];
pub const LEVEL_BANDS: [(u8, u8); 8] = [
    (1, 10),
    (11, 20),
    (21, 30),
    (31, 40),
    (41, 50),
    (51, 60),
    (61, 70),
    (71, 75),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Melee(Skill),
    Armor,
    Ranged(RangedKind),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub item: Item,
    pub key: String,
    pub level: u8,
    pub jobs: u32,
    pub kind: Kind,
    pub slots: u16,
    pub defense: u16,
    pub damage: u16,
    pub delay: u16,
    pub stack: u16,
    pub shield: u8,
    pub modifiers: [i16; 7],
    pub buy: u32,
}
impl Row {
    /// Source masks remain frozen in `jobs`; ordinary registered gear uses this
    /// explicit additive permission overlay for newly completed jobs.
    pub fn registered_jobs(&self) -> u32 {
        crate::martial_gear_access::registered_jobs(self.item, self.jobs)
    }
    pub fn supplier(&self) -> u32 {
        if self.kind == Kind::Armor {
            ARMOR_SUPPLIER
        } else {
            WEAPON_SUPPLIER
        }
    }
    pub fn offer(&self) -> Offer {
        Offer {
            item: self.item,
            buy: self.buy,
            sell: 0,
        }
    }
}
struct Catalog {
    rows: Vec<Row>,
    weapons: Vec<Weapon>,
    armor: Vec<Armor>,
    ranged: Vec<Gear>,
}
fn parse_kind(key: &str) -> Option<Kind> {
    Some(match key {
        "armor" => Kind::Armor,
        "h2h" => Kind::Melee(Skill::HandToHand),
        "dagger" => Kind::Melee(Skill::Dagger),
        "sword" => Kind::Melee(Skill::Sword),
        "greatsword" => Kind::Melee(Skill::GreatSword),
        "axe" => Kind::Melee(Skill::Axe),
        "greataxe" => Kind::Melee(Skill::GreatAxe),
        "scythe" => Kind::Melee(Skill::Scythe),
        "polearm" => Kind::Melee(Skill::Polearm),
        "club" => Kind::Melee(Skill::Club),
        "staff" => Kind::Melee(Skill::Staff),
        "Bow" => Kind::Ranged(RangedKind::Bow),
        "Crossbow" => Kind::Ranged(RangedKind::Crossbow),
        "Gun" => Kind::Ranged(RangedKind::Gun),
        "Returning" => Kind::Ranged(RangedKind::Returning),
        "Thrown" => Kind::Ranged(RangedKind::Thrown),
        "Arrow" => Kind::Ranged(RangedKind::Arrow),
        "Bolt" => Kind::Ranged(RangedKind::Bolt),
        "Bullet" => Kind::Ranged(RangedKind::Bullet),
        _ => return None,
    })
}
fn parse(source: &str) -> Result<Catalog, String> {
    crate::martial_gear_access::validate_definition()?;
    if source.len() > 32_768 {
        return Err("Equipment extension source exceeds its bound".into());
    }
    let mut lines = source
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    if lines.next() != Some("FFXI_GEAR_EXTENSIONS 1")
        || lines.next()
            != Some(
                "policy own-items40048-40094 authored-offline no-resale source-bound-paid-stock",
            )
        || lines.next() != Some("supplier weapons 244 17776714")
        || lines.next() != Some("supplier armor 248 17793038")
    {
        return Err("Unknown equipment extension policy or sources".into());
    }
    let mut rows = Vec::new();
    for line in lines {
        let f: Vec<_> = line.split_whitespace().collect();
        if f.len() != 20 || f[0] != "row" {
            return Err("Malformed equipment extension row".into());
        }
        let n = |index: usize| {
            f[index]
                .parse::<u32>()
                .map_err(|_| "Invalid equipment extension number".to_owned())
        };
        let small = |index: usize| {
            n(index)?
                .try_into()
                .map_err(|_| "Equipment extension value overflow".to_owned())
        };
        let mut modifiers = [0; 7];
        for (index, value) in modifiers.iter_mut().enumerate() {
            *value = f[12 + index]
                .parse()
                .map_err(|_| "Invalid equipment extension modifier")?;
        }
        let row = Row {
            item: Item::decode(n(1)?)?,
            key: f[2].into(),
            level: n(3)?
                .try_into()
                .map_err(|_| "Equipment extension level overflow")?,
            jobs: u32::from_str_radix(f[4], 16)
                .map_err(|_| "Invalid equipment extension job mask")?,
            kind: parse_kind(f[5]).ok_or("Unsupported equipment extension kind")?,
            slots: u16::from_str_radix(f[6], 16)
                .map_err(|_| "Invalid equipment extension slot mask")?,
            defense: small(7)?,
            damage: small(8)?,
            delay: small(9)?,
            stack: small(10)?,
            shield: n(11)?
                .try_into()
                .map_err(|_| "Equipment extension shield overflow")?,
            modifiers,
            buy: n(19)?,
        };
        if row.item as u32 != ITEM_BASE + rows.len() as u32
            || rows.len() >= COUNT
            || !row.key.starts_with("gear.ext.")
            || !row
                .key
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'.')
            || !(1..=75).contains(&row.level)
            || row.jobs == 0
            || row.jobs & !0x001f_fffe != 0
            || row.buy == 0
            || row.buy > 1_000_000
            || row
                .modifiers
                .iter()
                .any(|value| !(-10..=10).contains(value))
            || rows.iter().any(|old: &Row| old.key == row.key)
        {
            return Err("Invalid or duplicate equipment extension row".into());
        }
        let valid = match row.kind {
            Kind::Armor => {
                row.damage == 0
                    && row.delay == 0
                    && row.stack == if paired(row.item) { 2 } else { 1 }
                    && row.defense <= 60
                    && matches!(
                        row.slots,
                        0x0002
                            | 0x0010
                            | 0x0020
                            | 0x0040
                            | 0x0080
                            | 0x0100
                            | 0x0200
                            | 0x0400
                            | 0x1800
                            | 0x6000
                            | 0x8000
                    )
                    && if row.slots == 2 {
                        (1..=2).contains(&row.shield)
                    } else {
                        row.shield == 0
                    }
            }
            Kind::Melee(_) => {
                row.slots == 1
                    && row.damage > 0
                    && row.damage <= 150
                    && (48..=600).contains(&row.delay)
                    && row.stack == 1
                    && row.defense == 0
                    && row.shield == 0
                    && row.modifiers == [0; 7]
            }
            Kind::Ranged(kind) => {
                row.slots == 1 << kind.slot() as u8
                    && row.damage > 0
                    && row.damage <= 100
                    && (120..=600).contains(&row.delay)
                    && row.defense == 0
                    && row.shield == 0
                    && row.modifiers == [0; 7]
                    && row.stack == if kind.slot() == Slot::Ammo { 99 } else { 1 }
            }
        };
        if !valid {
            return Err("Equipment extension kind/slot/metadata disagree".into());
        }
        rows.push(row);
    }
    if rows.len() != COUNT {
        return Err("Incomplete equipment extension catalog".into());
    }
    let weapons = rows
        .iter()
        .filter(|row| matches!(row.kind, Kind::Melee(_)))
        .map(|row| Weapon {
            item: row.item,
            level: row.level,
            jobs: row.registered_jobs(),
            damage: row.damage,
            client_delay: row.delay,
        })
        .collect();
    let armor = rows
        .iter()
        .filter(|row| row.kind == Kind::Armor)
        .map(|row| Armor {
            item: row.item,
            revision: 1,
            key: row.key.clone(),
            level: row.level,
            slots: row.slots,
            jobs: row.jobs,
            defense: row.defense,
            modifiers: row.modifiers,
            buy: row.buy,
            sell: 0,
        })
        .collect();
    let ranged = rows
        .iter()
        .filter_map(|row| match row.kind {
            Kind::Ranged(kind) => Some(Gear {
                item: row.item,
                level: row.level,
                jobs: row.registered_jobs(),
                damage: row.damage,
                delay: row.delay,
                stack: row.stack,
                kind,
                buy: row.buy,
            }),
            _ => None,
        })
        .collect();
    Ok(Catalog {
        rows,
        weapons,
        armor,
        ranged,
    })
}
fn catalog() -> Result<&'static Catalog, String> {
    static DATA: OnceLock<Result<Catalog, String>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}
pub fn validate_definition() -> Result<(), String> {
    catalog().map(|_| ())
}
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn contains(item: Item) -> bool {
    (ITEM_BASE..=ITEM_END).contains(&(item as u32))
}
/// Only these six ordinary accessory rows support two owned copies. A const
/// closed list keeps inventory limits independent of catalog initialization.
pub const fn paired(item: Item) -> bool {
    matches!(
        item,
        Item::FieldEarring1
            | Item::FieldEarring25
            | Item::FieldEarring50
            | Item::FieldEarring75
            | Item::FieldRing25
            | Item::FieldRing50
    )
}
pub fn owned(bag: crate::inventory::Bag, storage: crate::storage::Storage) -> bool {
    bag.weapon.is_some_and(contains)
        || bag
            .stacks
            .iter()
            .chain(storage.slots())
            .any(|stack| stack.item.is_some_and(contains))
        || Slot::ALL
            .into_iter()
            .any(|slot| bag.equipped(slot).is_some_and(contains))
}
pub fn requires_families(item: Item) -> bool {
    family(item).is_some_and(|skill| Skill::EXTENDED.contains(&skill))
}
pub fn family_owned(bag: crate::inventory::Bag, storage: crate::storage::Storage) -> bool {
    bag.weapon.is_some_and(requires_families)
        || bag
            .stacks
            .iter()
            .chain(storage.slots())
            .any(|stack| stack.item.is_some_and(requires_families))
}
pub fn rows() -> Result<&'static [Row], String> {
    Ok(&catalog()?.rows)
}
pub fn definition(item: Item) -> Option<&'static Row> {
    rows().ok()?.iter().find(|row| row.item == item)
}
pub fn weapon_catalog() -> &'static [Weapon] {
    &catalog().expect("validated equipment extensions").weapons
}
pub fn armor_catalog() -> &'static [Armor] {
    &catalog().expect("validated equipment extensions").armor
}
pub fn ranged_catalog() -> &'static [Gear] {
    &catalog().expect("validated equipment extensions").ranged
}
pub fn armor_definition(item: Item) -> Option<&'static Armor> {
    armor_catalog().iter().find(|row| row.item == item)
}
pub fn ranged_definition(item: Item) -> Option<&'static Gear> {
    ranged_catalog().iter().find(|row| row.item == item)
}
pub fn family(item: Item) -> Option<Skill> {
    match definition(item)?.kind {
        Kind::Melee(skill) => Some(skill),
        _ => None,
    }
}
pub fn shield_kind(item: Item) -> Option<u8> {
    definition(item).and_then(|row| (row.shield != 0).then_some(row.shield))
}
pub fn is_two_handed(item: Item) -> bool {
    family(item).is_some_and(|skill| {
        matches!(
            skill,
            Skill::HandToHand
                | Skill::Staff
                | Skill::GreatSword
                | Skill::GreatAxe
                | Skill::Scythe
                | Skill::Polearm
        )
    })
}
pub fn offers_for(actor: u32) -> Result<Vec<Offer>, String> {
    if !SUPPLIERS.iter().any(|(id, _, _)| *id == actor) {
        return Err("Unknown equipment extension supplier".into());
    }
    Ok(rows()?
        .iter()
        .filter(|row| row.supplier() == actor)
        .map(Row::offer)
        .collect())
}
pub fn validate_runtime() -> Result<(), String> {
    validate_definition()?;
    for row in rows()? {
        if let Kind::Melee(skill) = row.kind {
            for job in AVAILABLE_JOBS.into_iter().chain([Job::DarkKnight]) {
                if row.registered_jobs() & (1 << job as u8) != 0
                    && crate::melee_skills::cap(job, row.level, skill) == 0
                {
                    return Err("Equipment extension weapon authorizes an ungraded job".into());
                }
            }
        }
        if let Kind::Ranged(kind) = row.kind {
            for job in AVAILABLE_JOBS.into_iter().chain([Job::DarkKnight]) {
                if row.registered_jobs() & (1 << job as u8) != 0
                    && crate::melee_skills::cap(job, row.level, kind.skill()) == 0
                {
                    return Err("Equipment extension ranged gear authorizes an ungraded job".into());
                }
            }
        }
    }
    Ok(())
}
pub fn validate_area(area: &Area) -> Result<(), String> {
    for (actor, ordinal, name) in SUPPLIERS {
        if area.binding().area_ordinal == ordinal {
            crate::landscapes::validate(area)?;
            if area
                .actor(actor)
                .is_none_or(|row| row.role != Role::Interactable || row.name != name)
            {
                return Err(
                    "Equipment extension source is absent or has the wrong role/name".into(),
                );
            }
        }
    }
    Ok(())
}
/// Old stock remains the predecessor's responsibility. This validates only the
/// independently introduced rows, each at one exact ordinary supplier/price.
pub fn validate_sources(shops: &[&Shop]) -> Result<bool, String> {
    validate_runtime()?;
    if !shops
        .iter()
        .any(|shop| shop.offers().iter().any(|offer| contains(offer.item)))
    {
        return Ok(false);
    }
    for row in rows()? {
        let sources: Vec<_> = shops
            .iter()
            .filter(|shop| shop.offer(row.item).is_some())
            .collect();
        if sources.len() != 1
            || sources[0].actor() != row.supplier()
            || sources[0].offer(row.item) != Some(row.offer())
        {
            return Err(
                "Incomplete, duplicated or conflicting equipment extension acquisition".into(),
            );
        }
    }
    Ok(true)
}

/// Counts every currently registered runtime item. The BEFORE view excludes only
/// this pack, retaining ordinary gear, artifacts and effect gear from older packs.
pub fn coverage_report() -> String {
    let mut text = String::from(
        "Counts are wearable item/slot alternatives at each band's upper level; lower-level gear carries forward. Each cell is BEFORE→AFTER. Main counts all melee families; Range/Ammo counts include returning/consumable weapons.\n\n",
    );
    for job in AVAILABLE_JOBS {
        text.push_str(&format!("### {}\n\n| Band | Main | Sub | Range | Ammo | Head | Body | Hands | Legs | Feet | Neck | Waist | Ear L/R | Ring L/R | Back |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n", job.label()));
        for (low, high) in LEVEL_BANDS {
            text.push_str(&format!("| {low}–{high} |"));
            for slot in [
                Slot::Main,
                Slot::Sub,
                Slot::Range,
                Slot::Ammo,
                Slot::Head,
                Slot::Body,
                Slot::Hands,
                Slot::Legs,
                Slot::Feet,
                Slot::Neck,
                Slot::Waist,
                Slot::EarLeft,
                Slot::RingLeft,
                Slot::Back,
            ] {
                let mut items = std::collections::BTreeSet::new();
                if slot == Slot::Main {
                    for row in crate::equipment::all_weapons()
                        .filter(|row| row.jobs & (1 << job as u8) != 0 && row.level <= high)
                    {
                        items.insert(row.item as u32);
                    }
                } else {
                    for row in crate::loadout::all_armor().filter(|row| {
                        row.jobs & (1 << job as u8) != 0
                            && row.level <= high
                            && row.slots & (1 << slot as u8) != 0
                    }) {
                        items.insert(row.item as u32);
                    }
                    for row in crate::ranged_gear::catalog()
                        .expect("validated ranged catalog")
                        .iter()
                        .chain(crate::equipment_mods::ranged_catalog())
                        .chain(ranged_catalog())
                        .filter(|row| {
                            row.jobs & (1 << job as u8) != 0
                                && row.level <= high
                                && row.kind.slot() == slot
                        })
                    {
                        items.insert(row.item as u32);
                    }
                }
                let before = items
                    .iter()
                    .filter(|id| !(ITEM_BASE..=ITEM_END).contains(*id))
                    .count();
                text.push_str(&format!(" {before}→{} |", items.len()));
            }
            text.push('\n');
        }
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        area::{Actor, Binding},
        campaign::Campaign,
        currency::Wallet,
        inventory::Bag,
        jobs::Career,
        journey::Journey,
    };
    use glam::Vec3;
    fn area(actor: u32) -> Area {
        let (_, ordinal, name) = SUPPLIERS.iter().find(|(id, _, _)| *id == actor).unwrap();
        Area::new_with_spawn(
            Binding {
                scene: crate::landscapes::VERIFIED
                    .iter()
                    .find(|row| row.area == *ordinal)
                    .unwrap()
                    .scene,
                area_ordinal: *ordinal,
                entity_slot: 1,
                entity_source: 2,
                area_source: 3,
            },
            vec![Actor {
                id: actor,
                source_row: 1,
                name: (*name).into(),
                home: Vec3::Z * 2.,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
            Vec3::ZERO,
        )
        .unwrap()
    }
    fn career(job: Job, level: u8) -> Career {
        let mut c = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
        if level > 50 {
            c.award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(15)
                    .unwrap(),
                crate::job_content::rules_for(c).unwrap(),
            )
            .unwrap();
            for unlock in [
                Career::unlock_first_limit_break,
                Career::unlock_mountains,
                Career::unlock_crests,
                Career::unlock_clouds,
                Career::unlock_stars,
            ] {
                unlock(&mut c).unwrap();
            }
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap()
                .saturating_sub(c.xp_of(job)),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }
    #[test]
    fn gear_extensions_fill_real_slot_and_terminal_family_gaps_without_changing_owned_rows() {
        validate_runtime().unwrap();
        assert_eq!(rows().unwrap().len(), COUNT);
        assert_eq!(weapon_catalog().len(), 10);
        assert_eq!(armor_catalog().len(), 29);
        assert_eq!(ranged_catalog().len(), 8);
        for job in AVAILABLE_JOBS {
            for slot in [Slot::Neck, Slot::Waist, Slot::Back] {
                for level in [20, 40, 60, 75] {
                    assert!(armor_catalog().iter().any(|row| row.level == level
                        && row.slots & (1 << slot as u8) != 0
                        && row.jobs & (1 << job as u8) != 0));
                }
            }
            for slot in [Slot::Head, Slot::Body, Slot::Hands, Slot::Legs, Slot::Feet] {
                assert!(armor_catalog().iter().any(|row| row.level == 75
                    && row.slots & (1 << slot as u8) != 0
                    && row.jobs & (1 << job as u8) != 0));
            }
        }
        assert_eq!(
            crate::equipment::definition(Item::BronzeSword)
                .map(|row| (row.damage, row.client_delay)),
            Some((6, 231))
        );
        assert_eq!(
            crate::loadout::definition(Item::LauanShield).map(|row| (
                row.level,
                row.defense,
                row.buy
            )),
            Some((1, 1, 50))
        );
        assert_eq!(
            family(Item::decode(40076).unwrap()),
            Some(Skill::HandToHand)
        );
        assert_eq!(shield_kind(Item::decode(40094).unwrap()), Some(2));
    }
    #[test]
    fn gear_extensions_require_complete_exact_sources_but_allow_predecessor_stock() {
        let a = area(WEAPON_SUPPLIER);
        let b = area(ARMOR_SUPPLIER);
        validate_area(&a).unwrap();
        validate_area(&b).unwrap();
        let weapons = Shop::new(&a, WEAPON_SUPPLIER, offers_for(WEAPON_SUPPLIER).unwrap()).unwrap();
        let armor = Shop::new(&b, ARMOR_SUPPLIER, offers_for(ARMOR_SUPPLIER).unwrap()).unwrap();
        assert!(validate_sources(&[&weapons, &armor]).unwrap());
        assert!(validate_sources(&[&weapons]).is_err());
        let mut wrong = offers_for(ARMOR_SUPPLIER).unwrap();
        wrong[0].buy += 1;
        let wrong = Shop::new(&b, ARMOR_SUPPLIER, wrong).unwrap();
        assert!(validate_sources(&[&weapons, &wrong]).is_err());
        let mut old_and_new = armor.offers().to_vec();
        old_and_new.push(Offer {
            item: Item::LauanShield,
            buy: 50,
            sell: 6,
        });
        let added = Shop::new(&b, ARMOR_SUPPLIER, old_and_new).unwrap();
        assert!(validate_sources(&[&weapons, &added]).unwrap());
    }
    #[test]
    fn gear_extensions_normal_paid_trade_equips_and_roundtrips_without_free_rewards() {
        let c = career(Job::Paladin, 75);
        let a = area(ARMOR_SUPPLIER);
        let shop = Shop::new(&a, ARMOR_SUPPLIER, offers_for(ARMOR_SUPPLIER).unwrap()).unwrap();
        let item = Item::decode(40072).unwrap();
        let mut bag = Bag::default();
        bag.enable_loadout(c, Journey::Available).unwrap();
        let mut wallet = Wallet::default().prepare();
        let before = (bag, wallet);
        assert!(shop.trade(&mut bag, &mut wallet, item, 1, false).is_err());
        assert_eq!((bag, wallet), before);
        wallet.credit(1_000_000);
        let paid = wallet.gil();
        shop.trade(&mut bag, &mut wallet, item, 1, false).unwrap();
        assert_eq!(paid - wallet.gil(), definition(item).unwrap().buy);
        assert!(!bag.equip_slot(Slot::Body, Some(item), career(Job::Paladin, 74)));
        assert!(bag.equip_slot(Slot::Body, Some(item), c));
        let decoded = Bag::decode(&bag.encode(), Journey::Available).unwrap();
        assert_eq!(decoded.stacks, bag.stacks);
        assert_eq!(decoded.loadout, bag.loadout);
        assert_eq!(Wallet::decode(&wallet.encode()).unwrap(), wallet);
        // A full bag takes no more; the worn piece is not sold.
        let room = (bag.capacity() - bag.used()) as u16;
        assert!(bag.add(item, room));
        let before = (bag, wallet);
        assert!(shop.trade(&mut bag, &mut wallet, item, 1, false).is_err());
        assert_eq!((bag, wallet), before);
        assert!(bag.remove(item, room));
        assert!(shop.trade(&mut bag, &mut wallet, item, 1, true).is_err());
        let a = area(WEAPON_SUPPLIER);
        let ranged_shop =
            Shop::new(&a, WEAPON_SUPPLIER, offers_for(WEAPON_SUPPLIER).unwrap()).unwrap();
        let arrow = Item::decode(40091).unwrap();
        let before = wallet.gil();
        ranged_shop
            .trade(&mut bag, &mut wallet, arrow, 12, false)
            .unwrap();
        assert_eq!(bag.count(arrow), 12);
        assert_eq!(before - wallet.gil(), 12 * definition(arrow).unwrap().buy);
    }
    #[test]
    fn gear_extensions_runtime_coverage() {
        validate_runtime().unwrap();
        println!("{}", coverage_report());
    }
    #[test]
    fn gear_extensions_paid_accessory_pairs_fill_both_slots_and_keep_two_copy_limit() {
        let c = career(Job::Paladin, 75);
        let source = area(ARMOR_SUPPLIER);
        let shop = Shop::new(&source, ARMOR_SUPPLIER, offers_for(ARMOR_SUPPLIER).unwrap()).unwrap();
        for row in rows().unwrap().iter().filter(|row| paired(row.item)) {
            assert_eq!(row.stack, 2);
            let (left, right) = if row.slots == 0x1800 {
                (Slot::EarLeft, Slot::EarRight)
            } else {
                (Slot::RingLeft, Slot::RingRight)
            };
            let mut bag = Bag::default();
            bag.enable_loadout(c, Journey::Available).unwrap();
            let mut wallet = Wallet::default().prepare();
            assert!(wallet.credit(1_000_000));
            let gil = wallet.gil();
            shop.trade(&mut bag, &mut wallet, row.item, 2, false)
                .unwrap();
            assert_eq!(gil - wallet.gil(), row.buy * 2);
            assert!(bag.equip_slot(left, Some(row.item), c));
            assert!(bag.equip_slot(right, Some(row.item), c));
            assert_eq!(bag.equipped_count(row.item), 2);
            assert_eq!(
                crate::attributes::equipped(bag),
                row.modifiers.map(|value| value * 2)
            );
            let naked =
                crate::attributes::base(crate::attributes::Race::Hume, Job::Paladin, 75, None);
            let equipped = crate::attributes::player(c, bag);
            for stat in crate::attributes::Attribute::ALL {
                assert_eq!(
                    equipped.get(stat),
                    naked
                        .get(stat)
                        .saturating_add_signed(row.modifiers[stat as usize] * 2)
                );
            }
            bag.validate(Journey::Available).unwrap();
            bag.loadout.validate(bag, c).unwrap();
            assert_eq!(Bag::decode(&bag.encode(), Journey::Available).unwrap(), bag);
            let room = (bag.capacity() - bag.used()) as u16;
            assert!(bag.add(row.item, room));
            let before = (bag, wallet);
            assert!(shop
                .trade(&mut bag, &mut wallet, row.item, 1, false)
                .is_err());
            assert_eq!((bag, wallet), before);
            assert!(bag.remove(row.item, room));
            assert!(bag.equip_slot(left, None, c));
            assert_eq!(bag.equipped(right), Some(row.item));
            assert_eq!(bag.count(row.item), 2);
            assert_eq!(bag.equipped_count(row.item), 1);
            assert_eq!(crate::attributes::equipped(bag), row.modifiers);
            assert_eq!(Bag::decode(&bag.encode(), Journey::Available).unwrap(), bag);
        }
        assert_eq!(
            rows()
                .unwrap()
                .iter()
                .filter(|row| paired(row.item))
                .count(),
            6
        );
        assert!(!paired(Item::TerminalSword));
        assert_eq!(crate::inventory::stack_limit(Item::TerminalSword), 99);
        assert_eq!(crate::inventory::stack_limit(Item::BronzeSword), 99);
        assert_eq!(crate::inventory::stack_limit(Item::HeimsEarring), 1);
        assert_eq!(crate::inventory::stack_limit(Item::LauanShield), 99);
    }
}
