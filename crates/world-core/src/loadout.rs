//! Versioned equipment foundation. Owned plain DEF metadata; defensive formula,
//! prices and always-available supply are explicit offline policies.
use crate::{
    inventory::{Bag, Item},
    jobs::Career,
};
use std::sync::OnceLock;
pub const RECORD_SIZE: usize = 16 + 15 * 4;
const SOURCE: &str = include_str!("../content/campaign/armor.txt");
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Slot {
    Main,
    Sub,
    Range,
    Ammo,
    Head,
    Body,
    Hands,
    Legs,
    Feet,
    Neck,
    Waist,
    EarLeft,
    EarRight,
    RingLeft,
    RingRight,
    Back,
}
impl Slot {
    pub const ALL: [Self; 16] = [
        Self::Main,
        Self::Sub,
        Self::Range,
        Self::Ammo,
        Self::Head,
        Self::Body,
        Self::Hands,
        Self::Legs,
        Self::Feet,
        Self::Neck,
        Self::Waist,
        Self::EarLeft,
        Self::EarRight,
        Self::RingLeft,
        Self::RingRight,
        Self::Back,
    ];
    pub fn decode(v: u8) -> Result<Self, String> {
        Self::ALL
            .get(v as usize)
            .copied()
            .ok_or("Unknown equipment slot".into())
    }
    pub fn label(self) -> &'static str {
        [
            "Main",
            "Sub",
            "Range",
            "Ammo",
            "Head",
            "Body",
            "Hands",
            "Legs",
            "Feet",
            "Neck",
            "Waist",
            "Left ear",
            "Right ear",
            "Left ring",
            "Right ring",
            "Back",
        ][self as usize]
    }
}
#[derive(Clone, Debug)]
pub struct Armor {
    pub item: Item,
    pub revision: u32,
    pub key: String,
    pub level: u8,
    pub slots: u16,
    pub jobs: u32,
    pub defense: u16,
    pub modifiers: [i16; 7],
    pub buy: u32,
    pub sell: u32,
}
pub fn catalog() -> Result<&'static [Armor], String> {
    static DATA: OnceLock<Result<Vec<Armor>, String>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut lines = SOURCE
            .lines()
            .filter(|s| !s.is_empty() && !s.starts_with('#'));
        if lines.next() != Some("FFXI_ARMOR 1") {
            return Err("Unknown armor catalog revision".into());
        }
        let mut out: Vec<Armor> = Vec::new();
        for line in lines {
            let f = line.split_whitespace().collect::<Vec<_>>();
            if f.len() != 10 || f[0] != "item" {
                return Err("Invalid armor catalog row".into());
            }
            let n = |i: usize| {
                f[i].parse::<u32>()
                    .map_err(|_| "Invalid armor catalog number".to_string())
            };
            let a = Armor {
                item: Item::decode(n(1)?)?,
                revision: n(2)?,
                key: f[3].into(),
                level: n(4)?.try_into().map_err(|_| "Armor level overflow")?,
                slots: u16::from_str_radix(f[5], 16).map_err(|_| "Armor slot mask")?,
                jobs: u32::from_str_radix(f[6], 16).map_err(|_| "Armor job mask")?,
                defense: n(7)?.try_into().map_err(|_| "Armor defense overflow")?,
                modifiers: [0; 7],
                buy: n(8)?,
                sell: n(9)?,
            };
            if a.revision != 1
                || !a.key.starts_with("gear.")
                || a.level == 0
                || a.level > 75
                || a.slots == 0
                || a.slots & 15 != if a.slots == 2 { 2 } else { 0 }
                || a.jobs == 0
                || a.jobs & !0x7ffffe != 0
                || a.defense == 0
                || a.defense > 999
                || a.buy == 0
                || a.sell > a.buy
                || out.iter().any(|old| old.item == a.item || old.key == a.key)
            {
                return Err("Unsupported armor definition".into());
            }
            out.push(a);
        }
        if out.len() != 22 {
            return Err("Incomplete armor revision1 catalog".into());
        }
        Ok(out)
    })
    .as_ref()
    .map(Vec::as_slice)
    .map_err(Clone::clone)
}
pub fn all_armor() -> impl Iterator<Item = &'static Armor> {
    catalog()
        .expect("validated armor")
        .iter()
        .chain(
            crate::stat_gear::catalog()
                .expect("validated stat gear")
                .iter(),
        )
        .chain(
            crate::progression_armor::catalog()
                .expect("validated progression armor")
                .iter(),
        )
        .chain(
            crate::shield_gear::armor()
                .expect("validated shield gear")
                .iter(),
        )
        .chain(crate::artifact_chains::armor_catalog().iter())
        .chain(crate::paladin_rewards::armor_catalog().iter())
        .chain(crate::dark_knight_rewards::armor_catalog().iter())
        .chain(crate::ranger_rewards::armor_catalog().iter())
        .chain(crate::samurai_rewards::armor_catalog().iter())
        .chain(crate::beastmaster_gear::armor_catalog().iter())
        .chain(crate::dragoon_gear::armor_catalog().iter())
        .chain(crate::summoner_gear::armor_catalog().iter())
        .chain(crate::puppetmaster_gear::armor_catalog().iter())
        .chain(crate::bard_items::armor_catalog().iter())
        .chain(crate::ninja_gear::armor_catalog().iter())
        .chain(crate::blue_gear::armor_catalog().iter())
        .chain(crate::corsair_gear::armor_catalog().iter())
        .chain(crate::dancer_gear::armor_catalog().iter())
        .chain(crate::scholar_gear::armor_catalog().iter())
        .chain(crate::gear_extensions::armor_catalog().iter())
        .chain(crate::equipment_mods::armor_catalog().iter())
        .chain(crate::expansion_gear::armor_catalog().iter())
        .chain(crate::kept_gear::armor_catalog().iter())
}
pub fn definition(item: Item) -> Option<&'static Armor> {
    // The kept pieces are by far the most: by their index.
    if let Some(kept) = crate::kept_gear::armor_definition(item) {
        return Some(kept);
    }
    catalog()
        .ok()?
        .iter()
        .find(|a| a.item == item)
        .or_else(|| crate::stat_gear::definition(item))
        .or_else(|| crate::progression_armor::definition(item))
        .or_else(|| crate::shield_gear::definition(item))
        .or_else(|| crate::artifact_chains::armor_definition(item))
        .or_else(|| crate::paladin_rewards::armor_definition(item))
        .or_else(|| crate::dark_knight_rewards::armor_definition(item))
        .or_else(|| crate::ranger_rewards::armor_definition(item))
        .or_else(|| crate::samurai_rewards::armor_definition(item))
        .or_else(|| crate::beastmaster_gear::armor_definition(item))
        .or_else(|| crate::dragoon_gear::armor_definition(item))
        .or_else(|| crate::summoner_gear::armor_definition(item))
        .or_else(|| crate::puppetmaster_gear::armor_definition(item))
        .or_else(|| crate::bard_items::armor_definition(item))
        .or_else(|| crate::ninja_gear::armor_definition(item))
        .or_else(|| crate::blue_gear::armor_definition(item))
        .or_else(|| crate::corsair_gear::armor_definition(item))
        .or_else(|| crate::dancer_gear::armor_definition(item))
        .or_else(|| crate::scholar_gear::armor_definition(item))
        .or_else(|| crate::gear_extensions::armor_definition(item))
        .or_else(|| crate::equipment_mods::armor_definition(item))
        .or_else(|| crate::expansion_gear::armor_definition(item))
}
/// Report missing acquisition sources for a pack introducing armor. Earlier
/// catalogs without armor remain valid legacy checkpoints.
pub fn validate_sources(shops: &[(u64, crate::area_shop::Definition)]) -> Result<bool, String> {
    if !shops
        .iter()
        .any(|(_, s)| s.offers().iter().any(|o| definition(o.item).is_some()))
    {
        return Ok(false);
    }
    let missing = catalog()?
        .iter()
        .filter(|a| {
            !shops
                .iter()
                .any(|(_, s)| s.offer(a.item).is_some_and(|o| o.buy > 0))
        })
        .map(|a| a.key.as_str())
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(format!(
            "Armor acquisition sources missing: {}",
            missing.join(", ")
        ));
    }
    Ok(true)
}
pub fn identity() -> u64 {
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| {
        crate::area::fingerprint(
            &[
                b"equipment-v1:main-prefix;15-slots;defense=base*100/(100+DEF*2);min1;shield-guard=+6;physical-melee-only;no-refill".as_slice(),
                SOURCE
                    .lines()
                    .filter(|l| !l.starts_with('#') && !l.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n")
                    .as_bytes(),
            ]
            .concat(),
        )
    })
}
fn legacy_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"equipment-v1:main-prefix;15-slots;defense=base*100/(100+DEF*2);min1;no-shield-block;physical-melee-only;no-refill".as_slice(),
            SOURCE
                .lines()
                .filter(|l| !l.starts_with('#') && !l.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
                .as_bytes(),
        ]
        .concat(),
    )
}
/// Shared physical-hit primitive; zero damage and unarmored damage are exact.
/// This is an authored interim formula, not FFXI's attack/defense ratio.
pub fn physical_damage(base: u16, defense: u16) -> u16 {
    if base == 0 {
        return 0;
    }
    ((u32::from(base) * 100 / (100 + u32::from(defense) * 2)) as u16).max(1)
}
/// Structural item/slot admission shared by intent codecs and saved bags.
/// Pet supplies have an Ammo classification, without damage/delay/armor rows.
pub fn supports_slot(slot: Slot, item: Item) -> bool {
    if crate::expansion_gear::is_handbell(item) {
        return slot == Slot::Range;
    }
    if crate::bard_items::is_instrument(item) {
        return crate::bard_items::supports_slot(slot, item);
    }
    if crate::puppetmaster_gear::supports_slot(slot, item) {
        return true;
    }
    if slot == Slot::Main {
        return item == Item::TrainingBlade || crate::equipment::definition(item).is_some();
    }
    if slot == Slot::Sub && crate::dual_wield::offhand_weapon(item) {
        return true;
    }
    if crate::beastmaster_gear::supply(item).is_some()
        || crate::dragoon_gear::supply(item).is_some()
    {
        return slot == Slot::Ammo;
    }
    crate::ranged_gear::definition(item).is_some_and(|g| g.kind.slot() == slot)
        || definition(item).is_some_and(|a| a.slots & (1 << slot as u8) != 0)
}
pub fn allowed(career: Career, slot: Slot, item: Item) -> bool {
    if crate::expansion_gear::is_handbell(item) {
        return crate::expansion_gear::handbell_allowed(career, slot, item);
    }
    if crate::bard_items::is_instrument(item) {
        return crate::bard_items::instrument_allowed(career, slot, item);
    }
    if crate::puppetmaster_gear::supports_slot(slot, item) {
        return crate::puppetmaster_gear::allowed(career, slot, item);
    }
    if slot == Slot::Main {
        return crate::equipment::allowed(career, item);
    }
    if slot == Slot::Sub && crate::dual_wield::offhand_weapon(item) {
        return crate::dual_wield::sub_allowed(career, item);
    }
    if crate::beastmaster_gear::supply(item).is_some() {
        return slot == Slot::Ammo && crate::beastmaster_gear::allowed_supply(career, item);
    }
    if crate::dragoon_gear::supply(item).is_some() {
        return slot == Slot::Ammo && crate::dragoon_gear::allowed_supply(career, item);
    }
    if let Some(g) = crate::ranged_gear::definition(item) {
        return g.kind.slot() == slot
            && career.main().is_some_and(|job| {
                g.jobs & (1 << job as u8) != 0
                    && crate::job_content::rules_for(career)
                        .and_then(|r| career.progress(job, r))
                        .is_ok_and(|p| p.level >= g.level)
            });
    }
    let Some(a) = definition(item) else {
        return false;
    };
    let Some(job) = career.main() else {
        return false;
    };
    a.slots & (1 << slot as u8) != 0
        && a.jobs & (1 << job as u8) != 0
        && crate::job_content::rules_for(career)
            .and_then(|r| career.progress(job, r))
            .is_ok_and(|p| p.level >= a.level)
}
/// A two-handed weapon for stance effects. Hand-to-hand occupies both slots
/// but does not qualify for Hasso or Seigan.
pub fn two_handed_weapon(item: Option<Item>) -> bool {
    two_handed(item) && item.is_some_and(|i| !crate::midgame::is_hand_to_hand(i))
}
/// Whether `sub` cannot be held beside the main weapon: a two-handed weapon
/// leaves room for a grip only, and a grip asks for one (hand-to-hand has no
/// place for it).
pub fn sub_conflicts(main: Option<Item>, sub: Item) -> bool {
    if crate::drop_gear::is_grip(sub) {
        !two_handed_weapon(main)
    } else {
        two_handed(main)
    }
}
pub fn two_handed(item: Option<Item>) -> bool {
    item.is_some_and(|i| {
        crate::midgame::staff(i)
            || crate::midgame::is_hand_to_hand(i)
            || crate::family_weapons::is_two_handed(i)
            || crate::blade_gear::two_handed(i)
            || crate::kept_gear::two_handed(i)
            || matches!(i, Item::Magoroku | Item::Peregrine | Item::KukulcanStaff)
            || matches!(
                crate::gear_extensions::family(i),
                Some(
                    crate::melee_skills::Skill::GreatSword
                        | crate::melee_skills::Skill::GreatAxe
                        | crate::melee_skills::Skill::Scythe
                        | crate::melee_skills::Skill::Polearm
                )
            )
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Loadout {
    enabled: bool,
    slots: [Option<Item>; 15],
}
impl Loadout {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn get(self, slot: Slot) -> Option<Item> {
        if slot == Slot::Main {
            None
        } else {
            self.slots[slot as usize - 1]
        }
    }
    pub(crate) fn enable(&mut self) {
        self.enabled = true;
    }
    pub(crate) fn set(&mut self, slot: Slot, item: Option<Item>) {
        self.slots[slot as usize - 1] = item;
    }
    pub fn defense(self) -> u16 {
        let worn = || self.slots.iter().flatten();
        let given: u16 = worn()
            .filter_map(|i| definition(*i))
            .map(|a| a.defense)
            .sum();
        given.saturating_sub(worn().map(|i| crate::drop_gear::defense_penalty(*i)).sum())
    }
    /// Equipment defense plus the authored flat guard supplied by an equipped shield.
    pub fn guarded_defense(self) -> u16 {
        self.defense()
            .saturating_add(if matches!(self.get(Slot::Sub), Some(Item::LauanShield)) {
                6
            } else {
                0
            })
    }
    pub fn validate(self, bag: Bag, career: Career) -> Result<(), String> {
        catalog()?;
        if !self.enabled {
            if self != Self::default()
                || bag.stacks.iter().any(|s| {
                    s.item.is_some_and(|i| {
                        definition(i).is_some()
                            || crate::ranged_gear::definition(i).is_some()
                            || crate::puppetmaster_gear::supports_slot(Slot::Range, i)
                            || crate::puppetmaster_gear::supports_slot(Slot::Ammo, i)
                            || crate::bard_items::is_instrument(i)
                            || crate::expansion_gear::is_handbell(i)
                    })
                })
            {
                return Err("Armor requires versioned equipment rules".into());
            }
            return Ok(());
        }
        if !bag.expanded() || career.campaign().is_none() {
            return Err("Equipment slots require expanded campaign inventory".into());
        }
        for slot in Slot::ALL.into_iter().skip(1) {
            if let Some(item) = self.get(slot) {
                if !allowed(career, slot, item) || bag.count(item) < bag.equipped_count(item) {
                    return Err(
                        "Equipped armor is unowned or ineligible for its slot, job or level".into(),
                    );
                }
            }
        }
        if self
            .get(Slot::Sub)
            .is_some_and(|i| sub_conflicts(bag.weapon, i))
        {
            return Err("Sub equipment conflicts with a two-handed main weapon".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.enabled {
            b[..4].copy_from_slice(b"EQP1");
            b[4..8].copy_from_slice(&1u32.to_le_bytes());
            b[8..16].copy_from_slice(&identity().to_le_bytes());
            for (item, row) in self.slots.iter().zip(b[16..].as_chunks_mut::<4>().0) {
                row.copy_from_slice(&item.map_or(0, |i| i as u32).to_le_bytes());
            }
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid equipment record size".into());
        }
        if b.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"EQP1"
            || b[4..8] != 1u32.to_le_bytes()
            || (b[8..16] != identity().to_le_bytes() && b[8..16] != legacy_identity().to_le_bytes())
        {
            return Err("Unknown equipment revision; retain the original save".into());
        }
        let mut out = Self {
            enabled: true,
            ..Self::default()
        };
        for (item, row) in out.slots.iter_mut().zip(b[16..].as_chunks::<4>().0) {
            let id = u32::from_le_bytes(*row);
            *item = if id == 0 {
                None
            } else {
                Some(Item::recorded(id)?)
            };
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        campaign::Campaign,
        jobs::{Career, Job},
        journey::Journey,
    };
    fn career(job: Job) -> Career {
        Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap()
    }
    #[test]
    fn typed_slot_intents_bind_items_and_reject_unknown_slots_and_payloads() {
        use crate::authority::{Command, Request};
        let request = Request {
            sequence: 9,
            command: Command::EquipSlot {
                slot: Slot::Body,
                item: Some(Item::BronzeHarness),
            },
        };
        let bytes = request.encode().unwrap();
        assert_eq!(Request::decode(&bytes).unwrap(), request);
        let mut bad = bytes;
        bad[24] = 16;
        assert!(Request::decode(&bad).is_err());
        let mut bad = bytes;
        bad[31] = 1;
        assert!(Request::decode(&bad).is_err());
        assert!(Request {
            sequence: 9,
            command: Command::EquipSlot {
                slot: Slot::Head,
                item: Some(Item::BronzeHarness)
            }
        }
        .encode()
        .is_err());
    }
    #[test]
    fn all_six_jobs_have_a_level_one_five_piece_set_with_owned_eligible_slots() {
        for job in Job::ALL {
            let c = career(job);
            let mut bag = Bag::default();
            bag.enable_loadout(c, Journey::Available).unwrap();
            for slot in [Slot::Head, Slot::Body, Slot::Hands, Slot::Legs, Slot::Feet] {
                let a = catalog()
                    .unwrap()
                    .iter()
                    .find(|a| a.level == 1 && allowed(c, slot, a.item))
                    .unwrap();
                assert!(bag.add(a.item, 1));
                assert!(bag.equip_slot(slot, Some(a.item), c));
            }
            assert!(bag.loadout.defense() >= 8);
            bag.loadout.validate(bag, c).unwrap();
            let mut decoded = Bag::decode(&bag.encode(), Journey::Available).unwrap();
            assert_eq!(decoded, bag);
            let body = bag.equipped(Slot::Body).unwrap();
            let before = bag;
            assert!(!bag.remove(body, 1));
            assert_eq!(bag, before);
            assert!(decoded.equip_slot(Slot::Body, None, c));
            assert!(decoded.remove(body, 1));
        }
    }
    #[test]
    fn restrictions_two_handed_conflicts_and_job_reconciliation_preserve_ownership() {
        let c = career(Job::Warrior);
        let mut bag = Bag::default();
        bag.enable_loadout(c, Journey::Available).unwrap();
        for item in [
            Item::LauanShield,
            Item::OnionStaff,
            Item::BronzeHarness,
            Item::LeatherVest,
            Item::Robe,
        ] {
            assert!(bag.add(item, 1));
        }
        assert!(bag.equip_slot(Slot::Sub, Some(Item::LauanShield), c));
        assert!(!bag.equip_slot(Slot::Body, Some(Item::LeatherVest), c));
        assert!(!bag.equip_slot(Slot::Body, Some(Item::Robe), c));
        assert!(!bag.equip_slot(Slot::Head, Some(Item::BronzeHarness), c));
        assert!(bag.equip(Some(Item::OnionStaff), c));
        assert_eq!(bag.equipped(Slot::Sub), None);
        assert!(!bag.equip_slot(Slot::Sub, Some(Item::LauanShield), c));
        assert!(bag.equip_slot(Slot::Body, Some(Item::BronzeHarness), c));
        let items = bag.stacks;
        bag.reconcile_loadout(career(Job::WhiteMage));
        assert_eq!(bag.equipped(Slot::Body), None);
        assert_eq!(bag.stacks, items);
        for index in [4, 8] {
            let mut bad = bag.loadout.encode();
            bad[index] ^= 1;
            assert!(Loadout::decode(&bad).is_err());
        }
    }
    #[test]
    fn shield_guard_is_player_equipment_and_old_equipment_records_migrate() {
        let c = career(Job::Warrior);
        let mut bag = Bag::default();
        bag.enable_loadout(c, Journey::Available).unwrap();
        assert!(bag.add(Item::LauanShield, 1));
        assert!(bag.equip_slot(Slot::Sub, Some(Item::LauanShield), c));
        assert_eq!(bag.loadout.guarded_defense(), bag.loadout.defense() + 6);

        let mut legacy = bag.loadout.encode();
        legacy[8..16].copy_from_slice(&legacy_identity().to_le_bytes());
        assert_eq!(Loadout::decode(&legacy).unwrap(), bag.loadout);
        assert_eq!(Loadout::decode(&bag.loadout.encode()).unwrap(), bag.loadout);
    }
    #[test]
    fn armor_reduces_melee_but_does_not_lend_player_defense_to_companions() {
        use crate::practice::{Opponent, Round};
        let mut unarmored = Round::for_opponent(Opponent::Scout, 100);
        unarmored.enemy_swing = Some(14);
        let mut armored = unarmored;
        let mut companion = unarmored;
        let raw =
            unarmored.tick_armored_events(false, true, false, 180, (true, 0), false)[1].unwrap();
        let reduced =
            armored.tick_armored_events(false, true, false, 180, (true, 11), false)[1].unwrap();
        let ally =
            companion.tick_armored_events(false, true, false, 180, (false, 11), false)[1].unwrap();
        assert_eq!(raw.amount, 12);
        assert!(reduced.amount < raw.amount);
        assert_eq!(ally.amount, raw.amount);
        assert_eq!(physical_damage(0, 99), 0);
        assert_eq!(physical_damage(12, 0), 12);
    }
}
