//! re916: monsters on the line, the fishing attire and the daily limit
//! (LandSandBoat's rules and data, `fishingutils.cpp` read as a reference
//! only; the code is the engine's own).
//!
//! Data (GPL, `content/lsb/`, derived copies of LandSandBoat data only;
//! `<work-dir>/re916/tools/write_fishing_extras.py`):
//! - `fishing-mobs.tsv`: `fishing_mob` (not disabled) of the zones
//!   `fishing-zones.tsv` keeps, with each spawn row's level range and look
//!   model (`data/zones/*/mobs.yaml`).
//! - `fishing-gear.tsv`: the gear `fishingutils.h` names and every item
//!   with the FISH modifier (`item_mods` 127), with its slot and
//!   `item_basic` values.
//!
//! Rules:
//! - **Monsters** ([`FishMob`]): outside cities the check weighs a monster
//!   pool (15 + 15 x moon pattern 3); an ordinary monster of the area is in
//!   it while it is not up; a notorious one needs its bait (or the
//!   alternative), and a rarity draw (the moon lowering the roll) or its
//!   respawn window passed, and adds 50 to the pool's weight. One monster
//!   of the pool is drawn evenly. A hooked monster fights as a large catch
//!   of its level (`fishing_mob` delay, movement, difficulty, ranking;
//!   LandSandBoat's regen for a monster, the notorious flags' random regen,
//!   heal and attack). Landed, it comes up two metres before the angler
//!   and fights (the authority, `fishing_actions`); bait is spent.
//! - **Chests** are not kept: LandSandBoat fishes up a chest only in its
//!   Brigand's Chart quest (the Jade Etui of Buburimu Peninsula), with no
//!   chest table of its own.
//! - **Attire** ([`Attire`]): the FISH modifier adds to the fishing level
//!   the check uses (not to skill-ups); the body, hands, legs and feet
//!   pieces `GetFishingGear` keeps raise the gold-arrow chance (Fisherman's
//!   0.5, Angler's 1, the apron and smock 3); the apron and smock move a
//!   quarter of the item pool's weight to no catch; the Fisher's Rope takes
//!   a second off the wait. ENGINE: a worn Pelican Ring gives a second
//!   skill-up roll and a worn Penguin Ring 2 more arrow delay and movement
//!   (retail: while its enchantment, used from the worn ring, lasts).
//!   Attire is chosen in the Fishing menu from what the character holds
//!   (the crafting satchel: the synthesis-made Fisherman's and Angler's
//!   sets); the other pieces have no engine source yet.
//! - **Daily limit** ([`FatigueLimit::Retail`], Settings > Gameplay, off by
//!   default): LandSandBoat's 200 catches and 20,000 fatigue a day, reset
//!   at midnight JST (the host's clock). A landed fish costs 25 (large 50;
//!   100 / 200 at least 17 levels over the angler; legendary 140, the four
//!   great legendaries 780), an item 400 (BaseSell 97 or more) or 25, a
//!   lost fish the same (1000 at least 40 levels over); the Ebisu rods take
//!   15 % off, the Lu Shang rods 5 %. Past either limit nothing bites.
//!   Kept in [`Angling`] beside the save (`.angling`).
use std::collections::BTreeMap;
use std::sync::OnceLock;

use super::{num, rows, ItemInfo, Rod, Store};

pub const MOBS_SOURCE: &str = include_str!("../content/lsb/fishing-mobs.tsv");
pub const GEAR_SOURCE: &str = include_str!("../content/lsb/fishing-gear.tsv");

/// One `fishing_mob` row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FishMob {
    pub zone: u16,
    /// The owned entity id (LandSandBoat's mob id).
    pub id: u32,
    pub name: String,
    /// The spawn row's level range.
    pub levels: (u8, u8),
    /// The template's look model.
    pub model: u16,
    /// The catch's fishing level.
    pub level: u8,
    pub min_length: u16,
    pub max_length: u16,
    pub ranking: u8,
    pub difficulty: u8,
    pub delay: u8,
    pub movement: u8,
    pub nm: bool,
    pub nm_flags: u32,
    /// 0 every area of the zone.
    pub area: u8,
    pub rarity: u16,
    /// Seconds.
    pub min_respawn: u32,
    pub max_respawn: u32,
    pub bait: u16,
    pub alt_bait: u16,
    pub key_item: u16,
    pub quest_only: bool,
    pub log: u8,
    pub quest: u8,
}

impl FishMob {
    /// The fishing area `area` and bait `bait` may hook it.
    pub fn takes(&self, area: u8, bait: u16) -> bool {
        (self.area == 0 || self.area == area)
            && (!self.nm
                || self.bait == 0
                || self.bait == bait
                || (self.alt_bait > 0 && self.alt_bait == bait))
    }
}

/// The gear slots the fishing attire uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Slot {
    Head = 0,
    Neck = 1,
    Body = 2,
    Hands = 3,
    Waist = 4,
    Legs = 5,
    Feet = 6,
    Ring1 = 7,
    Ring2 = 8,
}

impl Slot {
    pub const ALL: [Slot; 9] = [
        Slot::Head,
        Slot::Neck,
        Slot::Body,
        Slot::Hands,
        Slot::Waist,
        Slot::Legs,
        Slot::Feet,
        Slot::Ring1,
        Slot::Ring2,
    ];
    pub fn from_index(i: u8) -> Option<Self> {
        Self::ALL.get(usize::from(i)).copied()
    }
    pub fn name(self) -> &'static str {
        match self {
            Slot::Head => "Head",
            Slot::Neck => "Neck",
            Slot::Body => "Body",
            Slot::Hands => "Hands",
            Slot::Waist => "Waist",
            Slot::Legs => "Legs",
            Slot::Feet => "Feet",
            Slot::Ring1 => "Ring 1",
            Slot::Ring2 => "Ring 2",
        }
    }
    /// `fishing-gear.tsv`'s slot word.
    fn word(self) -> &'static str {
        match self {
            Slot::Head => "head",
            Slot::Neck => "neck",
            Slot::Body => "body",
            Slot::Hands => "hands",
            Slot::Waist => "waist",
            Slot::Legs => "legs",
            Slot::Feet => "feet",
            Slot::Ring1 | Slot::Ring2 => "ring",
        }
    }
    /// Whether a piece of `gear` sits in this slot.
    pub fn fits(self, gear: &Gear) -> bool {
        gear.slot == self.word()
    }
}

/// One `fishing-gear.tsv` row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gear {
    pub id: u16,
    pub slot: &'static str,
    /// The FISH modifier.
    pub fish: u8,
    /// A synthesis makes it (the crafting satchel holds it).
    pub craft: bool,
    pub info: ItemInfo,
}

// The gear ids LandSandBoat's fishingutils.h names.
const TLAHTLAMAH_GLASSES: u16 = 25608;
const TRAINEES_SPECTACLES: u16 = 11499;
const FISHERS_TORQUE: u16 = 10925;
const FISHERMANS_TUNICA: u16 = 13808;
const ANGLERS_TUNICA: u16 = 13809;
const FISHERMANS_APRON: u16 = 14400;
const FISHERMANS_SMOCK: u16 = 11337;
const FISHERMANS_GLOVES: u16 = 14070;
const ANGLERS_GLOVES: u16 = 14071;
const FISHERS_ROPE: u16 = 11768;
const FISHERMANS_HOSE: u16 = 14292;
const ANGLERS_HOSE: u16 = 14293;
const FISHERMANS_BOOTS: u16 = 14171;
const ANGLERS_BOOTS: u16 = 14172;
pub const PELICAN_RING: u16 = 15554;
pub const PENGUIN_RING: u16 = 15556;

struct Extras {
    mobs: BTreeMap<u32, FishMob>,
    gear: BTreeMap<u16, Gear>,
}

fn extras() -> &'static Extras {
    static T: OnceLock<Extras> = OnceLock::new();
    T.get_or_init(|| {
        let mobs = rows(MOBS_SOURCE)
            .map(|c| {
                assert_eq!(c.len(), 25, "fishing-mobs.tsv row {c:?}");
                let m = FishMob {
                    zone: num(&c, 0),
                    id: num(&c, 1),
                    name: c[2].to_string(),
                    levels: (num(&c, 3), num(&c, 4)),
                    model: num(&c, 5),
                    level: num(&c, 6),
                    min_length: num(&c, 7),
                    max_length: num(&c, 8),
                    ranking: num(&c, 9),
                    difficulty: num(&c, 10),
                    delay: num(&c, 11),
                    movement: num(&c, 12),
                    nm: c[13] == "1",
                    nm_flags: num(&c, 14),
                    area: num(&c, 15),
                    rarity: num(&c, 16),
                    min_respawn: num(&c, 17),
                    max_respawn: num(&c, 18),
                    bait: num(&c, 19),
                    alt_bait: num(&c, 20),
                    key_item: num(&c, 21),
                    quest_only: c[22] == "1",
                    log: num(&c, 23),
                    quest: num(&c, 24),
                };
                (m.id, m)
            })
            .collect();
        let gear = rows(GEAR_SOURCE)
            .map(|c| {
                assert_eq!(c.len(), 8, "fishing-gear.tsv row {c:?}");
                let slot = Slot::ALL
                    .into_iter()
                    .map(Slot::word)
                    .find(|w| *w == c[1])
                    .unwrap_or_else(|| panic!("fishing gear slot {c:?}"));
                let craft = c[3] == "craft";
                let g = Gear {
                    id: num(&c, 0),
                    slot,
                    fish: num(&c, 2),
                    craft,
                    info: ItemInfo {
                        id: num(&c, 0),
                        name: c[4].to_string(),
                        stack: num::<u16>(&c, 5).max(1),
                        sell: num(&c, 6),
                        flags: num(&c, 7),
                        store: Store::Craft,
                    },
                };
                (g.id, g)
            })
            .collect();
        Extras { mobs, gear }
    })
}

/// Fishing monster `id`.
pub fn mob(id: u32) -> Option<&'static FishMob> {
    extras().mobs.get(&id)
}
/// Every fishing monster (by id).
pub fn all_mobs() -> impl Iterator<Item = &'static FishMob> {
    extras().mobs.values()
}
/// The fishing monsters of `zone` (by id).
pub fn zone_mobs(zone: u16) -> impl Iterator<Item = &'static FishMob> {
    all_mobs().filter(move |m| m.zone == zone)
}
/// Fishing gear `id`.
pub fn gear(id: u16) -> Option<&'static Gear> {
    extras().gear.get(&id)
}
/// Every fishing gear row (by id).
pub fn all_gear() -> impl Iterator<Item = &'static Gear> {
    extras().gear.values()
}

/// The fishing attire worn (an item id per [`Slot`]; 0 none).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Attire(pub [u16; 9]);

impl Attire {
    pub fn get(&self, slot: Slot) -> u16 {
        self.0[slot as usize]
    }
    pub fn set(&mut self, slot: Slot, id: u16) {
        self.0[slot as usize] = id;
    }
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|i| *i == 0)
    }
    fn worn(&self, id: u16) -> bool {
        id != 0 && self.0.contains(&id)
    }
    /// Each piece is fishing gear of its slot, and a ring is not worn twice.
    pub fn validate(&self) -> Result<(), String> {
        for slot in Slot::ALL {
            let id = self.get(slot);
            if id != 0 && !gear(id).is_some_and(|g| slot.fits(g)) {
                return Err("Invalid fishing attire".into());
            }
        }
        let (a, b) = (self.get(Slot::Ring1), self.get(Slot::Ring2));
        if a != 0 && a == b {
            return Err("Invalid fishing attire".into());
        }
        Ok(())
    }
    /// The FISH modifier of everything worn (`GetFishingSkill`'s mod).
    pub fn fish_bonus(&self) -> u8 {
        self.0
            .iter()
            .filter_map(|id| gear(*id))
            .map(|g| g.fish)
            .fold(0u8, u8::saturating_add)
    }
    /// `CalculateLuckyTiming`'s gear modifier (the pieces `GetFishingGear`
    /// keeps).
    pub fn lucky_bonus(&self) -> f32 {
        let body = match self.get(Slot::Body) {
            FISHERMANS_TUNICA => 0.5,
            ANGLERS_TUNICA => 1.,
            FISHERMANS_APRON | FISHERMANS_SMOCK => 3.,
            _ => 0.,
        };
        let pair = |id: u16, fisherman: u16, angler: u16| {
            if id == fisherman {
                0.5
            } else if id == angler {
                1.
            } else {
                0.
            }
        };
        body + pair(self.get(Slot::Hands), FISHERMANS_GLOVES, ANGLERS_GLOVES)
            + pair(self.get(Slot::Legs), FISHERMANS_HOSE, ANGLERS_HOSE)
            + pair(self.get(Slot::Feet), FISHERMANS_BOOTS, ANGLERS_BOOTS)
    }
    /// The apron or smock: a quarter of the item pool to no catch.
    pub fn item_cut(&self) -> bool {
        matches!(self.get(Slot::Body), FISHERMANS_APRON | FISHERMANS_SMOCK)
    }
    /// The Fisher's Rope: a second off the wait.
    pub fn quick_wait(&self) -> bool {
        self.get(Slot::Waist) == FISHERS_ROPE
    }
    /// ENGINE: the Penguin Ring worn (2 more arrow delay and movement).
    pub fn penguin(&self) -> bool {
        self.worn(PENGUIN_RING)
    }
    /// ENGINE: the Pelican Ring worn (a second skill-up roll).
    pub fn pelican(&self) -> bool {
        self.worn(PELICAN_RING)
    }
    /// Gear `GetFishingGear` reads but no rule here uses (kept for the
    /// menu's note): the glasses, spectacles and torque.
    pub fn noted(id: u16) -> bool {
        matches!(
            id,
            TLAHTLAMAH_GLASSES | TRAINEES_SPECTACLES | FISHERS_TORQUE
        )
    }
}

/// The daily catch limit (Settings > Gameplay; session configuration,
/// never saved).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FatigueLimit {
    /// ENGINE (the default): no daily limit.
    #[default]
    None,
    /// LandSandBoat's retail limit: 200 catches and 20,000 fatigue a day.
    Retail,
}

impl FatigueLimit {
    pub const ALL: [FatigueLimit; 2] = [FatigueLimit::None, FatigueLimit::Retail];
    /// The settings file's value.
    pub fn id(self) -> &'static str {
        match self {
            FatigueLimit::None => "none",
            FatigueLimit::Retail => "retail",
        }
    }
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.id() == id)
    }
    pub fn label(self) -> &'static str {
        match self {
            FatigueLimit::None => "None (fish all day)",
            FatigueLimit::Retail => "Retail (200 catches a day)",
        }
    }
    pub fn short_label(self) -> &'static str {
        match self {
            FatigueLimit::None => "None",
            FatigueLimit::Retail => "Retail (200 a day)",
        }
    }
    pub fn is_retail(self) -> bool {
        self == FatigueLimit::Retail
    }
}

/// The retail daily limits.
pub const DAILY_CATCHES: u16 = 200;
pub const DAILY_FATIGUE: u32 = 20_000;

const GUGRUSAURUS: u16 = 5127;
const LIK: u16 = 5129;
const MATSYA: u16 = 5468;
const ABAIA: u16 = 5476;

/// The day (from 1970) of `utc` seconds in Japan (UTC+9): the limits reset
/// at midnight JST.
pub fn jst_day(utc: u64) -> u32 {
    ((utc + 9 * 3600) / 86_400).min(u64::from(u32::MAX)) as u32
}

/// `RodFatigue`: the Ebisu rods take 15 % off, the Lu Shang rods 5 %.
pub fn rod_fatigue(rod: u16, fatigue: u32) -> u32 {
    match rod {
        super::EBISU | super::EBISU_1 => fatigue * 85 / 100,
        super::LU_SHANG | super::LU_SHANG_1 => fatigue * 95 / 100,
        _ => fatigue,
    }
}
/// `CatchFatigue`: a landed fish's fatigue.
pub fn catch_fatigue(skill: u8, hook: &super::Hook) -> u32 {
    let large = hook.size == 1;
    if hook.legendary {
        return if [GUGRUSAURUS, LIK, MATSYA, ABAIA].contains(&hook.catch.id()) {
            780
        } else {
            140
        };
    }
    match (u16::from(hook.level) >= u16::from(skill) + 17, large) {
        (true, true) => 200,
        (true, false) => 100,
        (false, true) => 50,
        (false, false) => 25,
    }
}
/// A lost fish's fatigue (`FailedCatchFatigue`).
pub fn failed_fatigue(skill: u8, hook: &super::Hook) -> u32 {
    if u16::from(hook.level) >= u16::from(skill) + 40 {
        1000
    } else {
        catch_fatigue(skill, hook)
    }
}
/// `itemFatigue`: an item's fatigue by its BaseSell (0: none).
pub fn item_fatigue(id: u16) -> u32 {
    match super::item(id).map_or(0, |i| i.sell) {
        0 => 0,
        p if p >= 97 => 400,
        _ => 25,
    }
}

/// re916: what fishing keeps beside a save besides [`super::Record`]
/// (`.angling` sidecar): the attire worn and today's catches and fatigue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Angling {
    pub attire: Attire,
    /// The JST day the counts are for ([`jst_day`]).
    pub day: u32,
    pub catches: u16,
    pub fatigue: u32,
}

/// The encoded size of [`Angling`].
pub const ANGLING_SIZE: usize = 1 + 2 * 9 + 4 + 2 + 4;

impl Angling {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn validate(&self) -> Result<(), String> {
        self.attire.validate()?;
        if self.catches > DAILY_CATCHES + 1 || self.fatigue > DAILY_FATIGUE * 2 {
            return Err("Invalid fishing day".into());
        }
        Ok(())
    }
    /// Today's counts (none on another day).
    pub fn today(&self, day: u32) -> (u16, u32) {
        if self.day == day {
            (self.catches, self.fatigue)
        } else {
            (0, 0)
        }
    }
    /// LandSandBoat's `mayBite`: under both limits today.
    pub fn may_bite(&self, day: u32) -> bool {
        let (c, f) = self.today(day);
        c < DAILY_CATCHES && f < DAILY_FATIGUE
    }
    /// `chargeFishing`: add a catch (`daily` 1) or a loss (0) and its
    /// fatigue (after the rod's discount) to today's counts.
    pub fn charge(&mut self, day: u32, daily: u16, fatigue: u32, rod: u16) {
        let (c, f) = self.today(day);
        self.day = day;
        self.catches = c.saturating_add(daily).min(DAILY_CATCHES + 1);
        self.fatigue = f
            .saturating_add(rod_fatigue(rod, fatigue))
            .min(DAILY_FATIGUE * 2);
    }
    /// Version 1: the attire (nine u16), the day (u32), catches (u16) and
    /// fatigue (u32).
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(ANGLING_SIZE);
        b.push(1);
        for id in self.attire.0 {
            b.extend_from_slice(&id.to_le_bytes());
        }
        b.extend_from_slice(&self.day.to_le_bytes());
        b.extend_from_slice(&self.catches.to_le_bytes());
        b.extend_from_slice(&self.fatigue.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != ANGLING_SIZE || b[0] != 1 {
            return Err("Invalid fishing day record".into());
        }
        let u16_at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
        let u32_at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let mut attire = Attire::default();
        for (k, id) in attire.0.iter_mut().enumerate() {
            *id = u16_at(1 + 2 * k);
        }
        let a = Self {
            attire,
            day: u32_at(19),
            catches: u16_at(23),
            fatigue: u32_at(25),
        };
        a.validate()?;
        Ok(a)
    }
}

/// `CalculateMobModifiers`: the notorious flags' random regen bonus, heal
/// bonus and attack penalty.
pub fn mob_modifiers(flags: u32, rng: &mut super::Rng) -> (u8, u16, u16) {
    let mut regen = 0i32;
    let mut heal = 0i32;
    let mut attack = 0i32;
    if flags & 0x01 != 0 {
        regen += rng.range(0, 1);
    }
    if flags & 0x02 != 0 {
        regen += rng.range(1, 2);
    }
    if flags & 0x04 != 0 {
        heal += rng.range(0, 10);
    }
    if flags & 0x08 != 0 {
        heal += rng.range(15, 30);
    }
    if flags & 0x10 != 0 {
        attack += rng.range(0, 10);
    }
    if flags & 0x20 != 0 {
        attack += rng.range(15, 30);
    }
    (regen as u8, heal as u16, attack as u16)
}

/// `CalculateRegen` for a monster (no skill bonus for a notorious one;
/// the legendary rods take 3).
pub fn mob_regen(skill: u8, rod: &Rod, level: u8, nm: bool) -> u8 {
    let ebisu = rod.id == super::EBISU || rod.id == super::EBISU_1;
    let lu = rod.id == super::LU_SHANG || rod.id == super::LU_SHANG_1;
    let regen_mod = if rod.id == super::EBISU { 11 } else { 0 };
    let mut regen: i32 = 128;
    if rod.id != super::EBISU {
        regen += 1;
    }
    if lu || ebisu {
        regen -= 3;
    }
    let (s, c) = (i32::from(skill), i32::from(level));
    if !nm && c <= s + regen_mod - 12 {
        let div = if lu {
            1.4
        } else if ebisu {
            1.3
        } else {
            1.5
        };
        regen -= (1 + (((s + regen_mod) - 12 - c) as f32 / div).floor() as i32).min(regen);
    }
    regen.clamp(0, 182) as u8
}

#[cfg(test)]
#[path = "fishing_extras_tests.rs"]
mod tests;
