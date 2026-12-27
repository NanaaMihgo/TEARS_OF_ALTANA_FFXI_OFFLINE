//! Explicit ranged equipment and closed compatibility. Current owned metadata is
//! independent from combat formulae and the separately sourced Pebble era cap.
use crate::{
    area_shop::{Definition, Offer},
    inventory::{Bag, Item},
    jobs::{Career, Job},
    loadout::Slot,
    melee_skills::Skill,
    storage::Storage,
};
use std::sync::OnceLock;
pub const SOURCE: &str = include_str!("../content/campaign/ranged-gear.txt");
pub const SUPPLIER: u32 = 17_727_504;
pub const COUNT: usize = 29;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bow,
    Crossbow,
    Gun,
    Returning,
    Arrow,
    Bolt,
    Bullet,
    Thrown,
    /// A cannon and its shells: no bullet fits one.
    Cannon,
    Shell,
}
impl Kind {
    pub fn slot(self) -> Slot {
        match self {
            Self::Bow | Self::Crossbow | Self::Gun | Self::Returning | Self::Cannon => Slot::Range,
            _ => Slot::Ammo,
        }
    }
    pub fn skill(self) -> Skill {
        match self {
            Self::Bow | Self::Arrow => Skill::Archery,
            Self::Crossbow | Self::Gun | Self::Bolt | Self::Bullet | Self::Cannon | Self::Shell => {
                Skill::Marksmanship
            }
            _ => Skill::Throwing,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gear {
    pub item: Item,
    pub level: u8,
    pub jobs: u32,
    pub damage: u16,
    pub delay: u16,
    pub stack: u16,
    pub kind: Kind,
    pub buy: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Class {
    Bow = 1,
    Crossbow = 2,
    Gun = 3,
    Returning = 4,
    Thrown = 5,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot {
    pub range: Option<Item>,
    pub ammo: Option<Item>,
    pub skill: Skill,
    pub class: Class,
    pub damage: u16,
    pub launcher_delay: u16,
    pub ammo_delay: u16,
    pub consume: Option<Item>,
}
impl Shot {
    pub fn delay(self) -> u16 {
        self.launcher_delay.saturating_add(self.ammo_delay)
    }
}
// Exact approved source tuples, no inferred family/subtype compatibility.
type Approved = (u32, u8, u32, u16, u16, u16, Kind, u32);
const APPROVED: [Approved; COUNT] = [
    (17152, 1, 0x00003be2, 5, 360, 1, Kind::Bow, 510),
    (17154, 24, 0x00003be2, 19, 360, 1, Kind::Bow, 7660),
    (17157, 58, 0x00003be2, 37, 360, 1, Kind::Bow, 37340),
    (17160, 5, 0x00001982, 17, 540, 1, Kind::Bow, 1950),
    (17162, 30, 0x00001982, 43, 540, 1, Kind::Bow, 13300),
    (17164, 50, 0x00001982, 65, 540, 1, Kind::Bow, 31500),
    (17216, 1, 0x00000902, 6, 288, 1, Kind::Crossbow, 610),
    (17218, 30, 0x00000942, 19, 288, 1, Kind::Crossbow, 10900),
    (17220, 60, 0x00000942, 34, 288, 1, Kind::Crossbow, 39400),
    (17257, 15, 0x00022840, 14, 600, 1, Kind::Gun, 3650),
    (17274, 46, 0x00022840, 32, 600, 1, Kind::Gun, 24360),
    (17280, 14, 0x00000842, 11, 294, 1, Kind::Returning, 3060),
    (17282, 40, 0x00000842, 21, 294, 1, Kind::Returning, 18100),
    (17286, 68, 0x00092040, 30, 294, 1, Kind::Returning, 49240),
    (17290, 6, 0x00000842, 6, 323, 1, Kind::Returning, 960),
    (17296, 1, 0x0000ef5e, 5, 276, 12, Kind::Thrown, 6),
    (17298, 35, 0x0000ef5e, 24, 276, 99, Kind::Thrown, 42),
    (17299, 50, 0x0000ef5e, 32, 276, 99, Kind::Thrown, 57),
    (17307, 7, 0x00422162, 6, 168, 99, Kind::Thrown, 10),
    (17310, 36, 0x00422162, 15, 168, 99, Kind::Thrown, 33),
    (17311, 58, 0x00422162, 21, 168, 99, Kind::Thrown, 50),
    (17312, 50, 0x00022840, 55, 240, 99, Kind::Bullet, 80),
    (17320, 14, 0x00003be2, 14, 120, 99, Kind::Arrow, 21),
    (17321, 24, 0x00003be2, 19, 120, 99, Kind::Arrow, 31),
    (17330, 1, 0x00003be2, 5, 120, 99, Kind::Arrow, 6),
    (17337, 40, 0x00000902, 40, 192, 99, Kind::Bolt, 60),
    (17338, 52, 0x00000902, 50, 192, 99, Kind::Bolt, 76),
    (17339, 1, 0x00000902, 10, 192, 99, Kind::Bolt, 11),
    (17340, 22, 0x00022840, 46, 240, 99, Kind::Bullet, 57),
];
const PREDECESSOR: [(u32, u32, u32); 32] = [
    (4181, 100, 0),
    (4609, 60, 0),
    (4610, 1320, 0),
    (4611, 3780, 0),
    (4612, 9840, 0),
    (4613, 18300, 0),
    (4615, 2400, 0),
    (4620, 5000, 0),
    (4752, 780, 0),
    (4753, 4560, 0),
    (4754, 11160, 0),
    (4755, 17520, 0),
    (4757, 1020, 0),
    (4758, 5040, 0),
    (4759, 11520, 0),
    (4760, 17760, 0),
    (4762, 540, 0),
    (4763, 4080, 0),
    (4764, 10620, 0),
    (4765, 17280, 0),
    (4767, 60, 0),
    (4768, 3120, 0),
    (4769, 9180, 0),
    (4770, 16320, 0),
    (4772, 1260, 0),
    (4773, 5520, 0),
    (4774, 11880, 0),
    (4775, 18000, 0),
    (4777, 300, 0),
    (4778, 3600, 0),
    (4779, 9900, 0),
    (4780, 16800, 0),
];
fn parse(source: &str) -> Result<Vec<Gear>, String> {
    if source.len() > 8192 {
        return Err("Ranged gear source exceeds bound".into());
    }
    let mut lines = source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("FFXI_RANGED_GEAR 1") {
        return Err("Unknown ranged gear revision".into());
    }
    let mut out = Vec::<Gear>::new();
    for line in lines {
        let f = line.split_whitespace().collect::<Vec<_>>();
        if f.len() != 8 || out.len() == COUNT {
            return Err("Unsupported ranged fields/effects".into());
        }
        let n = |i: usize| f[i].parse::<u32>().map_err(|_| "Invalid ranged number");
        let kind = match f[6] {
            "Bow" => Kind::Bow,
            "Crossbow" => Kind::Crossbow,
            "Gun" => Kind::Gun,
            "Returning" => Kind::Returning,
            "Arrow" => Kind::Arrow,
            "Bolt" => Kind::Bolt,
            "Bullet" => Kind::Bullet,
            "Thrown" => Kind::Thrown,
            _ => return Err("Unknown ranged kind".into()),
        };
        let id = n(0)?;
        let level = n(1)?.try_into().map_err(|_| "Ranged level overflow")?;
        let jobs = u32::from_str_radix(f[2], 16).map_err(|_| "Ranged jobs")?;
        let damage = n(3)?.try_into().map_err(|_| "Ranged damage overflow")?;
        let delay = n(4)?.try_into().map_err(|_| "Ranged delay overflow")?;
        let stack = n(5)?.try_into().map_err(|_| "Ranged stack overflow")?;
        let buy = n(7)?;
        if !APPROVED.contains(&(id, level, jobs, damage, delay, stack, kind, buy))
            || out.iter().any(|p| p.item as u32 == id)
        {
            return Err("Unapproved/repriced ranged gear".into());
        }
        out.push(Gear {
            item: Item::decode(id)?,
            level,
            jobs,
            damage,
            delay,
            stack,
            kind,
            buy,
        });
    }
    if out.len() != COUNT {
        return Err("Incomplete ranged gear catalog".into());
    }
    Ok(out)
}
pub fn catalog() -> Result<&'static [Gear], String> {
    static DATA: OnceLock<Result<Vec<Gear>, String>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE))
        .as_ref()
        .map(Vec::as_slice)
        .map_err(Clone::clone)
}
pub fn definition(item: Item) -> Option<&'static Gear> {
    if let Some(kept) = crate::kept_gear::ranged_definition(item) {
        return Some(kept);
    }
    catalog()
        .ok()?
        .iter()
        .find(|g| g.item == item)
        .or_else(|| crate::equipment_mods::ranged_definition(item))
        .or_else(|| crate::gear_extensions::ranged_definition(item))
        .or_else(|| crate::ranger_rewards::ranged_definition(item))
        .or_else(|| crate::corsair_gear::ranged_definition(item))
        .or_else(|| crate::dancer_gear::ranged_definition(item))
}
pub fn owned(bag: Bag, storage: Storage) -> bool {
    bag.stacks
        .iter()
        .chain(storage.slots())
        .any(|s| s.item.is_some_and(|i| definition(i).is_some()))
        || [Slot::Range, Slot::Ammo]
            .into_iter()
            .any(|s| bag.loadout.get(s).is_some_and(|i| definition(i).is_some()))
}
pub fn offers() -> Result<Vec<Offer>, String> {
    Ok(catalog()?
        .iter()
        .map(|g| Offer {
            item: g.item,
            buy: g.buy,
            sell: 0,
        })
        .collect())
}
pub fn predecessor_offers() -> Result<Vec<Offer>, String> {
    PREDECESSOR
        .iter()
        .map(|&(id, buy, sell)| {
            Ok(Offer {
                item: Item::decode(id)?,
                buy,
                sell,
            })
        })
        .collect()
}
pub fn validate_sources(shops: &[&Definition]) -> Result<bool, String> {
    let introduced = offers()?;
    if !shops
        .iter()
        .any(|s| introduced.iter().any(|o| s.offer(o.item).is_some()))
    {
        return Ok(false);
    }
    let suppliers = shops
        .iter()
        .filter(|s| s.actor() == SUPPLIER)
        .collect::<Vec<_>>();
    let mut expected = predecessor_offers()?;
    expected.extend(introduced.iter().copied());
    if suppliers
        .iter()
        .any(|s| crate::elemental_area_magic::has_offers(s))
    {
        expected.extend(crate::elemental_area_magic::offers());
    }
    if shops.iter().any(|s| crate::complete_magic::has_offers(s)) {
        expected.extend(crate::complete_magic::offers());
    }
    expected.sort_unstable_by_key(|o| o.item as u32);
    if suppliers.len() != 1
        || suppliers[0].offers() != expected
        || introduced
            .iter()
            .any(|o| shops.iter().filter(|s| s.offer(o.item).is_some()).count() != 1)
    {
        return Err("Incomplete/conflicting ranged supplier/stock/prices".into());
    }
    Ok(true)
}
pub fn extend_shop(
    area: &crate::area::Definition,
    before: &Definition,
) -> Result<Definition, String> {
    before.validate_area(area)?;
    if before.actor() != SUPPLIER
        || area.binding().area_ordinal != 232
        || before.offers() != predecessor_offers()?
    {
        return Err("Ranged supplier predecessor differs; preserve original32offers".into());
    }
    let mut stock = before.offers().to_vec();
    stock.extend(offers()?);
    Definition::new(area, SUPPLIER, stock)
}
fn eligible(g: &Gear, job: Job, level: u8) -> Result<(), String> {
    if g.jobs & (1 << job as u8) == 0 {
        return Err(format!("{} cannot equip {}", job.label(), g.item.label()));
    }
    if level < g.level {
        return Err(format!(
            "{} requires main-job level{}",
            g.item.label(),
            g.level
        ));
    }
    Ok(())
}
pub fn shot_definition(range: Option<Item>, ammo: Option<Item>) -> Result<Shot, String> {
    let read = |i: Item| {
        definition(i).ok_or_else(|| format!("Unsupported ranged equipment: {}", i.label()))
    };
    match (range, ammo) {
        (Some(r), Some(a)) => {
            let r = read(r)?;
            let a = read(a)?;
            let class = match (r.kind, a.kind) {
                (Kind::Bow, Kind::Arrow) => Class::Bow,
                (Kind::Crossbow, Kind::Bolt) => Class::Crossbow,
                (Kind::Gun, Kind::Bullet) | (Kind::Cannon, Kind::Shell) => Class::Gun,
                _ => return Err("Launcher and ammunition are incompatible; returning weapons require an empty ammo slot".into()),
            };
            Ok(Shot {
                range: Some(r.item),
                ammo: Some(a.item),
                skill: r.kind.skill(),
                class,
                damage: r
                    .damage
                    .checked_add(a.damage)
                    .ok_or("Ranged damage overflow")?,
                launcher_delay: r.delay,
                ammo_delay: a.delay,
                consume: Some(a.item),
            })
        }
        (Some(i), None) => {
            let g = read(i)?;
            if g.kind != Kind::Returning {
                return Err("Matching ammunition required".into());
            }
            Ok(Shot {
                range: Some(i),
                ammo: None,
                skill: g.kind.skill(),
                class: Class::Returning,
                damage: g.damage,
                launcher_delay: g.delay,
                ammo_delay: 0,
                consume: None,
            })
        }
        (None, Some(i)) => {
            let g = read(i)?;
            if g.kind != Kind::Thrown {
                return Err("A matching launcher is required for this ammunition".into());
            }
            Ok(Shot {
                range: None,
                ammo: Some(i),
                skill: g.kind.skill(),
                class: Class::Thrown,
                damage: g.damage,
                launcher_delay: g.delay,
                ammo_delay: 0,
                consume: Some(i),
            })
        }
        (None, None) => Err(
            "Equip a launcher and matching ammunition, a returning weapon, or a thrown item".into(),
        ),
    }
}
fn shot_for(range: Option<Item>, ammo: Option<Item>, job: Job, level: u8) -> Result<Shot, String> {
    let out = shot_definition(range, ammo)?;
    for item in [range, ammo].into_iter().flatten() {
        eligible(definition(item).ok_or("Undefined ranged item")?, job, level)?;
    }
    Ok(out)
}
pub fn shot(range: Option<Item>, ammo: Option<Item>, career: Career) -> Result<Shot, String> {
    let job = career
        .main()
        .ok_or("Ranged attacks require an actual main job")?;
    let level = career
        .progress(job, crate::job_content::rules_for(career)?)?
        .level;
    shot_for(range, ammo, job, level)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranged_gear_exact_rows_era_stack_and_strict_sources() {
        assert_eq!(catalog().unwrap().len(), 29);
        assert_eq!(definition(Item::Pebble).unwrap().stack, 12);
        let row = SOURCE.lines().find(|l| l.starts_with("17296 ")).unwrap();
        for s in [
            SOURCE.replace(row, ""),
            format!("{SOURCE}{row}\n"),
            SOURCE.replace(row, &format!("{row} RangedAccuracy+1")),
            SOURCE.replace(row, &row.replace(" 12 Thrown", " 99 Thrown")),
            SOURCE.replace("FFXI_RANGED_GEAR 1", "FFXI_RANGED_GEAR 2"),
        ] {
            assert!(parse(&s).is_err())
        }
        assert!(!owned(Bag::default(), Storage::default()));
        let mut bag = Bag::default();
        assert!(bag.add(Item::Pebble, 1));
        assert!(owned(bag, Storage::default()));
    }
    #[test]
    fn ranged_gear_compatibility_payment_job_and_level_boundaries() {
        let all = catalog().unwrap();
        let mut count = 0;
        for r in all
            .iter()
            .filter(|g| matches!(g.kind, Kind::Bow | Kind::Crossbow | Kind::Gun))
        {
            for a in all
                .iter()
                .filter(|g| matches!(g.kind, Kind::Arrow | Kind::Bolt | Kind::Bullet))
            {
                let compatible = matches!(
                    (r.kind, a.kind),
                    (Kind::Bow, Kind::Arrow)
                        | (Kind::Crossbow, Kind::Bolt)
                        | (Kind::Gun, Kind::Bullet)
                );
                let job = if r.kind == Kind::Gun {
                    Job::Thief
                } else {
                    Job::Warrior
                };
                let shot = shot_for(Some(r.item), Some(a.item), job, 75);
                assert_eq!(shot.is_ok(), compatible, "{:?}+{:?}", r.item, a.item);
                if let Ok(s) = shot {
                    count += 1;
                    assert_eq!(s.consume, Some(a.item));
                    assert_eq!(s.damage, r.damage + a.damage);
                    assert_eq!(s.delay(), r.delay + a.delay)
                }
            }
        }
        assert_eq!(count, 31);
        assert!(shot_for(
            Some(Item::LightCrossbow),
            Some(Item::BronzeBolt),
            Job::Thief,
            75
        )
        .is_err());
        assert!(shot_for(Some(Item::BanditsGun), Some(Item::Bullet), Job::Warrior, 75).is_err());
        assert!(shot_for(Some(Item::BanditsGun), Some(Item::Bullet), Job::Thief, 21).is_err());
        assert!(shot_for(Some(Item::BanditsGun), Some(Item::Bullet), Job::Thief, 22).is_ok());
        assert!(shot_for(Some(Item::Boomerang), Some(Item::Pebble), Job::Warrior, 75).is_err());
        assert!(shot_for(None, Some(Item::Bullet), Job::Thief, 75).is_err());
        assert!(shot_for(Some(Item::Shortbow), None, Job::Warrior, 75).is_err());
        let r = shot_for(Some(Item::Boomerang), None, Job::Warrior, 75).unwrap();
        assert_eq!(r.consume, None);
        let t = shot_for(None, Some(Item::Pebble), Job::WhiteMage, 1).unwrap();
        assert_eq!(t.consume, Some(Item::Pebble));
        assert_eq!(t.class, Class::Thrown);
        assert!(shot_for(None, Some(Item::Pebble), Job::RedMage, 75).is_err());
        let c =
            Career::start_campaign_encounters(Job::WhiteMage, crate::campaign::Campaign::SanDoria)
                .unwrap();
        assert!(shot(None, Some(Item::Pebble), c).is_ok());
        assert!(shot(Some(Item::Shortbow), Some(Item::StoneArrow), c).is_err());
    }
    #[test]
    fn ranged_gear_fontoumant_preserves_exact_thirty_two_offers() {
        use crate::area::{Actor, Binding, Role};
        let area = crate::area::Definition::new(
            Binding {
                scene: 42,
                area_ordinal: 232,
                entity_slot: 1,
                entity_source: 91,
                area_source: 92,
            },
            [SUPPLIER, SUPPLIER + 1]
                .into_iter()
                .enumerate()
                .map(|(i, id)| Actor {
                    id,
                    source_row: i as u32 + 1,
                    name: format!("Diagnostic{i}"),
                    home: glam::Vec3::new(i as f32, 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                })
                .collect(),
        )
        .unwrap();
        let before = Definition::new(&area, SUPPLIER, predecessor_offers().unwrap()).unwrap();
        assert!(!validate_sources(&[&before]).unwrap());
        let after = extend_shop(&area, &before).unwrap();
        assert_eq!(after.offers().len(), 61);
        assert!(validate_sources(&[&after]).unwrap());
        assert_eq!(Definition::decode(&after.encode(), &area).unwrap(), after);
        for o in before.offers() {
            assert_eq!(after.offer(o.item), Some(*o))
        }
        assert!(extend_shop(&area, &after).is_err());
        for item in [Item::InstantWarp, Item::Pebble] {
            let mut offers = after.offers().to_vec();
            offers.iter_mut().find(|o| o.item == item).unwrap().buy += 1;
            assert!(
                validate_sources(&[&Definition::new(&area, SUPPLIER, offers).unwrap()]).is_err()
            )
        }
        let mut partial = after.offers().to_vec();
        partial.retain(|o| o.item != Item::Pebble);
        assert!(validate_sources(&[&Definition::new(&area, SUPPLIER, partial).unwrap()]).is_err());
        let elsewhere = Definition::new(&area, SUPPLIER + 1, vec![offers().unwrap()[0]]).unwrap();
        assert!(validate_sources(&[&after, &elsewhere]).is_err());
        assert!(validate_sources(&[&elsewhere]).is_err());
        assert!(validate_sources(&[&after, &after]).is_err());
    }
}
