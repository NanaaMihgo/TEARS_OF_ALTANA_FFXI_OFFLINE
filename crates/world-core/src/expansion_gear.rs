//! Geomancer and Rune Fencer gear and the Geomancy/Handbell skills (re801,
//! post-75 phase 3).
//!
//! `content/lsb/expansion-gear.tsv` (LandSandBoat's item_equipment,
//! item_weapon and item_mods rows) holds the two jobs' artifact, relic and
//! empyrean sets (Armor 2, item level 109) and the five handbells. Armor
//! joins the shared loadout catalog (`loadout::all_armor`), so its DEF and
//! STR..CHR reach the existing consumers; HP and MP raise the resource caps;
//! a handbell sits in the ranged slot (main Geomancer only) and its Handbell
//! skill, Geomancy skill and "Geomancy +N" feed the Geomancy potency rule.
//! The other modifiers (magic evasion, haste, Cardinal Chant ...) are listed
//! in the table's `other` column with no engine consumer.
//!
//! Skills: LandSandBoat grades Geomancy and Handbell C for the Geomancer.
//! Both are trained by completed Geomancy casts (Handbell only with a
//! handbell equipped). A career that has not cast Geomancy since re801 keeps
//! re796's rule (Geomancy at the grade-C cap of its level, Handbell 0); its
//! first cast adopts the record with Geomancy seeded at that cap, so a
//! Geomancer levelled before skill-ups existed loses nothing.
use crate::{
    inventory::{Bag, Item},
    jobs::{Career, Job},
    loadout::{Armor, Slot},
};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/expansion-gear.tsv");
/// LandSandBoat's handbell weapon skill.
pub const HANDBELL_SKILL: u8 = 45;
/// The Geomancy and Handbell grade (LandSandBoat data/skills.yaml: geo c).
pub const GRADE: &str = "C";
/// LandSandBoat's combined-skill ceiling of the potency rule.
pub const COMBINED_LIMIT: u16 = 900;

#[derive(Clone, Debug)]
pub struct Row {
    pub item: Item,
    pub name: &'static str,
    pub level: u8,
    pub item_level: u8,
    /// The engine's job bits (`1 << job`).
    pub jobs: u32,
    pub slots: u16,
    /// The slot gear table ordinal the client draws (LandSandBoat MId).
    pub model: u16,
    pub skill: u8,
    pub delay: u16,
    pub defense: u16,
    pub hp: u16,
    pub mp: u16,
    pub attributes: [i16; 7],
    pub geomancy: u16,
    pub handbell: u16,
    pub geomancy_bonus: u16,
    pub other: &'static str,
}
impl Row {
    pub fn handbell_item(&self) -> bool {
        self.skill == HANDBELL_SKILL
    }
}
fn parse() -> Result<Vec<Row>, String> {
    let mut lines = SOURCE
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty());
    if lines.next()
        != Some("id\tname\tlevel\tilevel\tjobs\tslot\tmodel\tskill\tdelay\tdmg\tdef\thp\tmp\tstr\tdex\tvit\tagi\tint\tmnd\tchr\tgeomancy\thandbell\tgeobonus\tother")
    {
        return Err("Invalid expansion gear header".into());
    }
    let mut out = Vec::new();
    for line in lines {
        let f: Vec<&'static str> = line.split('\t').collect();
        if f.len() != 24 {
            return Err("Invalid expansion gear row".into());
        }
        let n = |i: usize| {
            f[i].parse::<i64>()
                .map_err(|_| format!("Invalid expansion gear number: {line}"))
        };
        let item = Item::decode(n(0)? as u32)?;
        let lsb_jobs = n(4)? as u32;
        let row = Row {
            item,
            name: f[1],
            level: n(2)? as u8,
            item_level: n(3)? as u8,
            jobs: lsb_jobs << 1,
            slots: n(5)? as u16,
            model: n(6)? as u16,
            skill: n(7)? as u8,
            delay: n(8)? as u16,
            defense: n(10)? as u16,
            hp: n(11)? as u16,
            mp: n(12)? as u16,
            attributes: std::array::from_fn(|i| f[13 + i].parse().unwrap_or(0)),
            geomancy: n(20)? as u16,
            handbell: n(21)? as u16,
            geomancy_bonus: n(22)? as u16,
            other: f[23],
        };
        let geo_or_run =
            row.jobs == 1 << Job::Geomancer as u8 || row.jobs == 1 << Job::RuneFencer as u8;
        if !geo_or_run
            || !(1..=99).contains(&row.level)
            || row.handbell_item() != (row.slots == 1 << Slot::Range as u8)
            || !row.handbell_item() && row.slots.count_ones() != 1
            || out.iter().any(|r: &Row| r.item == row.item)
        {
            return Err(format!("Invalid expansion gear row {}", row.name));
        }
        out.push(row);
    }
    Ok(out)
}
pub fn rows() -> &'static [Row] {
    static DATA: OnceLock<Vec<Row>> = OnceLock::new();
    DATA.get_or_init(|| parse().expect("bundled expansion gear table"))
}
pub fn row(item: Item) -> Option<&'static Row> {
    rows().iter().find(|r| r.item == item)
}
pub fn is_gear(item: Item) -> bool {
    row(item).is_some()
}
pub fn is_handbell(item: Item) -> bool {
    row(item).is_some_and(Row::handbell_item)
}
pub(crate) fn armor_catalog() -> &'static [Armor] {
    static DATA: OnceLock<Vec<Armor>> = OnceLock::new();
    DATA.get_or_init(|| {
        rows()
            .iter()
            .filter(|r| !r.handbell_item())
            .map(|r| Armor {
                item: r.item,
                revision: 1,
                key: format!("gear.expansion.{}", r.name),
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
fn main_level(career: Career, job: Job) -> Option<u8> {
    if career.main() != Some(job) {
        return None;
    }
    let rules = crate::job_content::rules_for(career).ok()?;
    career.progress(job, rules).ok().map(|p| p.level)
}
/// A handbell: ranged slot, main Geomancer at its level.
pub fn handbell_allowed(career: Career, slot: Slot, item: Item) -> bool {
    let Some(r) = row(item).filter(|r| r.handbell_item()) else {
        return false;
    };
    slot == Slot::Range && main_level(career, Job::Geomancer).is_some_and(|l| l >= r.level)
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
/// Gear HP and MP for the resource caps.
pub fn resources(career: Career, bag: Bag) -> (u16, u16) {
    worn(career, bag).fold((0, 0), |(hp, mp), r| {
        (hp.saturating_add(r.hp), mp.saturating_add(r.mp))
    })
}
/// Gear Geomancy skill, Handbell skill and the strongest "Geomancy +N"
/// (LandSandBoat: only the highest single item counts).
pub fn bonuses(career: Career, bag: Bag) -> (u16, u16, u16) {
    worn(career, bag).fold((0, 0, 0), |(g, h, b), r| {
        (g + r.geomancy, h + r.handbell, b.max(r.geomancy_bonus))
    })
}
/// The equipped handbell, if any.
pub fn handbell(career: Career, bag: Bag) -> Option<&'static Row> {
    worn(career, bag).find(|r| r.handbell_item())
}

/// re801: whether the bag or the Mog safe holds an item a pre-re801 build cannot name (the
/// gear or a new spell scroll); such a save takes save162.
pub fn holds_new_items(bag: &Bag, storage: &crate::storage::Storage) -> bool {
    let held = |item: Item| bag.count(item) > 0 || storage.count(item) > 0;
    rows().iter().any(|r| held(r.item))
        || crate::expansion_magic::rows()
            .iter()
            .any(|r| Item::decode(r.scroll).is_ok_and(held))
}

/// The trained Geomancy and Handbell skills (whole-point tenths).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skills {
    adopted: bool,
    geomancy: u16,
    handbell: u16,
}
pub const RECORD_SIZE: usize = 16;
/// The skill cap (tenths) at a Geomancer level: grade C.
pub fn cap_tenths(level: u8) -> u16 {
    crate::melee_skills::grade_cap(GRADE, level).saturating_mul(10)
}
fn identity() -> u64 {
    crate::area::fingerprint(
        b"geomancy-handbell-skills-v1:grade-c:tenths:geo-casts:handbell-equipped:seeded-at-cap",
    )
}
impl Skills {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn adopted(self) -> bool {
        self.adopted
    }
    /// Raw skills in tenths (Geomancy, Handbell).
    pub fn raw(self) -> (u16, u16) {
        (self.geomancy, self.handbell)
    }
    /// Effective whole-point skills for a Geomancer level (Geomancy at the
    /// grade cap before adoption), each capped by the level's grade cap.
    pub fn effective(self, geomancer_level: u8, handbell_main: bool) -> (u16, u16) {
        let cap = cap_tenths(geomancer_level);
        let geomancy = if self.adopted {
            self.geomancy.min(cap)
        } else {
            cap
        };
        let handbell = if handbell_main {
            self.handbell.min(cap)
        } else {
            0
        };
        (geomancy / 10, handbell / 10)
    }
    /// A completed Geomancy cast at `level`: adopts (seeding Geomancy at the
    /// cap) and rolls a skill-up for Geomancy and, with a handbell, Handbell.
    /// `roll` is a percentile draw; returns the tenths gained (geo, bell).
    pub fn train(&mut self, level: u8, handbell_main: bool, roll: u8) -> (u16, u16) {
        let cap = cap_tenths(level);
        if !self.adopted {
            self.adopted = true;
            self.geomancy = cap;
        }
        // Engine-authored chance: certain far below the cap, 50% within 10
        // points of it; a gain of 0.1-0.5 points from the same draw.
        let gain = |value: &mut u16| {
            if *value >= cap {
                return 0;
            }
            let near = cap - *value <= 100;
            if near && roll >= 50 {
                return 0;
            }
            let step = u16::from(roll % 5) + 1;
            let before = *value;
            *value = (*value + step).min(cap);
            *value - before
        };
        let g = gain(&mut self.geomancy);
        let h = if handbell_main {
            gain(&mut self.handbell)
        } else {
            0
        };
        (g, h)
    }
    pub fn validate(self) -> Result<(), String> {
        let top = cap_tenths(99);
        if !self.adopted && self.used() || self.geomancy > top || self.handbell > top {
            return Err("Invalid Geomancy/Handbell skill record".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"XGS1");
        b[4..6].copy_from_slice(&self.geomancy.to_le_bytes());
        b[6..8].copy_from_slice(&self.handbell.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid Geomancy skill record length".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"XGS1" || b[8..16] != identity().to_le_bytes() {
            return Err("Unknown Geomancy skill record; preserve save".into());
        }
        let s = Self {
            adopted: true,
            geomancy: u16::from_le_bytes([b[4], b[5]]),
            handbell: u16::from_le_bytes([b[6], b[7]]),
        };
        s.validate()?;
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_table_holds_both_sets_and_the_handbells() {
        assert_eq!(rows().len(), 35);
        assert_eq!(rows().iter().filter(|r| r.handbell_item()).count(), 5);
        let tunic = row(Item::GeomancyTunic).unwrap();
        assert_eq!(
            (
                tunic.level,
                tunic.item_level,
                tunic.slots,
                tunic.model,
                tunic.defense,
                tunic.mp
            ),
            (99, 109, 32, 308, 91, 75)
        );
        assert_eq!(tunic.jobs, 1 << Job::Geomancer as u8);
        let coat = crate::loadout::definition(Item::RuneistCoat).unwrap();
        assert_eq!(
            (coat.defense, coat.jobs, coat.modifiers[0]),
            (104, 1 << 22, 15)
        );
        let bell = row(Item::MatreBell).unwrap();
        assert_eq!(
            (bell.level, bell.slots, bell.model, bell.mp),
            (1, 4, 113, 5)
        );
        assert_eq!(
            row(Item::Dunna).map(|r| (r.handbell, r.geomancy_bonus)),
            Some((18, 5))
        );
        assert!(crate::loadout::definition(Item::MatreBell).is_none());
        for r in rows() {
            assert_eq!(Item::decode(r.item as u32).unwrap(), r.item);
            assert!(r.item as u32 >= 21_000);
        }
    }
    #[test]
    fn skills_seed_at_the_cap_train_and_round_trip() {
        let mut s = Skills::default();
        assert_eq!(s.encode(), [0; RECORD_SIZE]);
        assert_eq!(s.effective(50, true).0, cap_tenths(50) / 10);
        assert_eq!(s.effective(50, true).1, 0);
        let (g, h) = s.train(50, true, 0);
        assert_eq!(g, 0); // seeded at the cap
        assert_eq!(h, 1);
        assert_eq!(s.raw(), (cap_tenths(50), 1));
        // A level later the cap rises and Geomancy trains again.
        assert!(s.train(51, false, 3).0 > 0);
        assert_eq!(Skills::decode(&s.encode()).unwrap(), s);
        let mut bad = s.encode();
        bad[9] ^= 1;
        assert!(Skills::decode(&bad).is_err());
        let mut bad = s.encode();
        bad[4..6].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(Skills::decode(&bad).is_err());
    }
}
