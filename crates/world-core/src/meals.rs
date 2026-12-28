//! Food and the simple medicines of the crafting satchel.
//!
//! **Food.** A food item is eaten from the satchel (`authority::
//! crafting_actions::Intent::Use`): one is consumed and its effect lasts
//! LandSandBoat's duration, one meal at a time (a second is refused while
//! one lasts, as LandSandBoat's `foodOnItemCheck`). The effects are
//! LandSandBoat's data (`content/lsb/food-effects.tsv`: each script's
//! `effect:addMod` list). The engine applies the ones it has rules for:
//!
//! - the seven attributes (`State::player_attributes`);
//! - flat HP and MP, and HP and MP by percent up to a cap
//!   (`State::resource_caps`; LandSandBoat's `FOOD_HPP`/`FOOD_HP_CAP`);
//! - attack, defense and accuracy by percent up to a cap, and flat attack,
//!   defense, accuracy and evasion (`physical::player`; LandSandBoat adds
//!   `min(stat * percent / 100, cap)`).
//!
//! - every modifier the worn gear can have too (HP and MP while resting,
//!   Store TP, killer effects, resistances, magic accuracy and the rest):
//!   `State::gear` adds the meal's ([`Meal::modifier`]);
//! - ranged attack, ranged accuracy and magic accuracy by percent;
//! - what helps a synthesis or a fisher ([`Craft`]).
//!
//! **ENGINE**: LandSandBoat
//! refuses raw fish to all but Mithra and raw meat to all but Galka; the
//! engine lets every race eat them.
//!
//! **Medicines** (`content/lsb/medicines.tsv`): potions and ethers restore
//! LandSandBoat's HP or MP at once; the Remedy and the Panacea remove the
//! afflictions and status effects of their scripts that the engine has
//! (**ENGINE**: the Remedy always removes disease; LandSandBoat rolls even
//! odds). A medicine that would do nothing is refused and not spent.
//!
//! The meal rides beside the save (`world_host::meals`, `.meal`): the item
//! and the ticks left.
use crate::gear_mods::Mod;
use std::sync::OnceLock;

pub const FOODS: &str = include_str!("../content/lsb/food-effects.tsv");
pub const MEDICINES: &str = include_str!("../content/lsb/medicines.tsv");

/// What a meal changes while it lasts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    /// STR, DEX, VIT, AGI, INT, MND, CHR (`attributes::Attribute` order).
    pub attributes: [i16; 7],
    pub hp: i16,
    pub mp: i16,
    /// Percent of the base value, and the most it adds.
    pub hp_percent: (u16, u16),
    pub mp_percent: (u16, u16),
    pub attack_percent: (u16, u16),
    pub defense_percent: (u16, u16),
    pub accuracy_percent: (u16, u16),
    pub ranged_attack_percent: (u16, u16),
    pub ranged_accuracy_percent: (u16, u16),
    pub magic_accuracy_percent: (u16, u16),
    pub attack: i16,
    pub defense: i16,
    pub accuracy: i16,
    pub evasion: i16,
    pub craft: Craft,
}

/// What a meal does for a synthesis: percent points of success, 512ths of
/// high quality, percent points off a lost material and on a skill gain; and
/// the last for a catch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Craft {
    pub success: u8,
    pub quality: u8,
    pub loss: u8,
    pub gain: u8,
    pub fishing: u8,
}

impl Effects {
    /// What the meal gives, in the game's stat words ("STR +5",
    /// "Attack +25% (max. 60)"); a penalty with its minus sign.
    pub fn labels(&self) -> Vec<String> {
        const NAMES: [&str; 7] = ["STR", "DEX", "VIT", "AGI", "INT", "MND", "CHR"];
        let flat = |name: &str, v: i16| (v != 0).then(|| format!("{name} {v:+}"));
        let percent = |name: &str, (percent, cap): (u16, u16)| {
            (percent > 0).then(|| format!("{name} +{percent}% (max. {cap})"))
        };
        [
            flat("HP", self.hp),
            percent("HP", self.hp_percent),
            flat("MP", self.mp),
            percent("MP", self.mp_percent),
        ]
        .into_iter()
        .chain(
            NAMES
                .iter()
                .zip(self.attributes)
                .map(|(name, v)| flat(name, v)),
        )
        .chain([
            flat("Attack", self.attack),
            percent("Attack", self.attack_percent),
            flat("Defense", self.defense),
            percent("Defense", self.defense_percent),
            flat("Accuracy", self.accuracy),
            percent("Accuracy", self.accuracy_percent),
            percent("Ranged Attack", self.ranged_attack_percent),
            percent("Ranged Accuracy", self.ranged_accuracy_percent),
            percent("Magic Accuracy", self.magic_accuracy_percent),
            flat("Evasion", self.evasion),
            flat("Synthesis success rate", self.craft.success.into()),
            flat("High-quality success rate", self.craft.quality.into()),
            flat("Synthesis material loss", -i16::from(self.craft.loss)),
            flat("Synthesis skill gain rate", self.craft.gain.into()),
            flat("Fishing skill gain rate", self.craft.fishing.into()),
        ])
        .flatten()
        .collect()
    }
    /// `base` with a percent bonus up to its cap (LandSandBoat's
    /// `min(base * percent / 100, cap)`).
    pub fn percent(base: u16, (percent, cap): (u16, u16)) -> u16 {
        let bonus = (u32::from(base) * u32::from(percent) / 100).min(u32::from(cap));
        (u32::from(base) + bonus).min(u32::from(u16::MAX)) as u16
    }
    /// `base` with a flat bonus or penalty.
    pub fn flat(base: u16, delta: i16) -> u16 {
        (i32::from(base) + i32::from(delta)).clamp(0, i32::from(u16::MAX)) as u16
    }
    /// A maximum HP or MP with the meal: the percent bonus of the base,
    /// then the flat one, at least 1 and at most 9999.
    pub fn resource(base: u16, percent: (u16, u16), flat: i16) -> u16 {
        Self::flat(Self::percent(base, percent), flat).clamp(1, 9999)
    }
}

/// One food of the table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Food {
    pub item: u16,
    pub name: &'static str,
    pub seconds: u32,
    pub effects: Effects,
    /// The modifiers it shares with worn gear.
    pub more: Vec<(Mod, i32)>,
    /// How many of its modifiers the engine applies, and how many it has.
    pub applied: u8,
    pub mods: u8,
}

impl Food {
    /// Everything it gives, in the game's words.
    pub fn labels(&self) -> Vec<String> {
        let mut out = self.effects.labels();
        out.extend(
            self.more
                .iter()
                .map(|(m, v)| format!("{} {v:+}{}", words(*m), if m.percent() { "%" } else { "" })),
        );
        out
    }
}
/// A shared modifier in the game's words.
fn words(m: Mod) -> &'static str {
    match m {
        Mod::RestHp => "HP recovered while healing",
        Mod::RestMp => "MP recovered while healing",
        Mod::StoreTp => "\"Store TP\"",
        Mod::SubtleBlow => "\"Subtle Blow\"",
        Mod::DoubleAttack => "\"Double Attack\"",
        Mod::TripleAttack => "\"Triple Attack\"",
        Mod::Enmity => "Enmity",
        Mod::RangedAccuracy => "Ranged Accuracy",
        Mod::RangedAttack => "Ranged Attack",
        Mod::MagicAccuracy => "Magic Accuracy",
        Mod::MagicAttack => "\"Magic Atk. Bonus\"",
        Mod::MagicDefense => "\"Magic Def. Bonus\"",
        Mod::MagicEvasion => "Magic Evasion",
        Mod::DefensePercent => "Defense",
        Mod::FireEvasion => "Resistance against fire",
        Mod::WindEvasion => "Resistance against wind",
        Mod::EarthEvasion => "Resistance against earth",
        Mod::DarkEvasion => "Resistance against dark",
        Mod::SleepResist => "\"Resist Sleep\"",
        Mod::PoisonResist => "\"Resist Poison\"",
        Mod::ParalyzeResist => "\"Resist Paralyze\"",
        Mod::BlindResist => "\"Resist Blind\"",
        Mod::SilenceResist => "\"Resist Silence\"",
        Mod::PetrifyResist => "\"Resist Petrify\"",
        Mod::VirusResist => "\"Resist Virus\"",
        Mod::StunResist => "\"Resist Stun\"",
        Mod::CurseResist => "\"Resist Curse\"",
        Mod::GravityResist => "\"Resist Gravity\"",
        Mod::SlowResist => "\"Resist Slow\"",
        Mod::AmnesiaResist => "\"Resist Amnesia\"",
        Mod::CharmResist => "\"Resist Charm\"",
        Mod::BeastKiller => "\"Beast Killer\"",
        Mod::PlantoidKiller => "\"Plantoid Killer\"",
        Mod::AquanKiller => "\"Aquan Killer\"",
        Mod::BirdKiller => "\"Bird Killer\"",
        Mod::UndeadKiller => "\"Undead Killer\"",
        Mod::ArcanaKiller => "\"Arcana Killer\"",
        Mod::DragonKiller => "\"Dragon Killer\"",
        Mod::AmorphKiller => "\"Amorph Killer\"",
        Mod::DemonKiller => "\"Demon Killer\"",
        Mod::LizardKiller => "\"Lizard Killer\"",
        Mod::VerminKiller => "\"Vermin Killer\"",
        Mod::CombatSkillUp => "Combat skill gain rate",
        Mod::MagicSkillUp => "Magic skill gain rate",
        other => other.name(),
    }
}

/// What a medicine removes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cure {
    Affliction(crate::friendly_afflictions::Effect),
    Status(crate::monster_skills::Status),
}

/// One medicine of the table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Medicine {
    pub item: u16,
    pub name: &'static str,
    pub hp: u16,
    pub mp: u16,
    pub cures: Vec<Cure>,
}

fn body(text: &'static str, header: &str) -> Result<Vec<Vec<&'static str>>, String> {
    let mut lines = text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some(header) {
        return Err(format!("meal table header {header:?}"));
    }
    let n = header.split('\t').count();
    lines
        .map(|l| {
            let f: Vec<&'static str> = l.split('\t').collect();
            if f.len() == n {
                Ok(f)
            } else {
                Err(format!("meal table row: {l}"))
            }
        })
        .collect()
}

fn parse_foods() -> Result<Vec<Food>, String> {
    let mut out: Vec<Food> = Vec::new();
    for f in body(FOODS, "item\tname\tseconds\tkind\tmods")? {
        let bad = || format!("food row: {}", f.join("\t"));
        let item: u16 = f[0].parse().map_err(|_| bad())?;
        let seconds: u32 = f[2].parse().map_err(|_| bad())?;
        if !matches!(f[3], "basic" | "raw_fish" | "raw_meat")
            || seconds == 0
            || seconds > 24 * 3600
            || out.last().is_some_and(|p| p.item >= item)
            || crate::crafting::item(item).is_none()
        {
            return Err(bad());
        }
        let mut e = Effects::default();
        let mut more = Vec::new();
        let (mut applied, mut mods) = (0u8, 0u8);
        for m in f[4].split(',') {
            let (name, value) = m.split_once(':').ok_or_else(bad)?;
            let v: i16 = value.parse().map_err(|_| bad())?;
            let u = v.max(0) as u16;
            mods += 1;
            applied += 1;
            match name {
                "STR" => e.attributes[0] = v,
                "DEX" => e.attributes[1] = v,
                "VIT" => e.attributes[2] = v,
                "AGI" => e.attributes[3] = v,
                "INT" => e.attributes[4] = v,
                "MND" => e.attributes[5] = v,
                "CHR" => e.attributes[6] = v,
                "FOOD_HP" => e.hp = v,
                "FOOD_MP" => e.mp = v,
                "FOOD_HPP" => e.hp_percent.0 = u,
                "FOOD_HP_CAP" => e.hp_percent.1 = u,
                "FOOD_MPP" => e.mp_percent.0 = u,
                "FOOD_MP_CAP" => e.mp_percent.1 = u,
                "FOOD_ATTP" => e.attack_percent.0 = u,
                "FOOD_ATT_CAP" => e.attack_percent.1 = u,
                "FOOD_DEFP" => e.defense_percent.0 = u,
                "FOOD_DEF_CAP" => e.defense_percent.1 = u,
                "FOOD_ACCP" => e.accuracy_percent.0 = u,
                "FOOD_ACC_CAP" => e.accuracy_percent.1 = u,
                "ATT" => e.attack = v,
                "DEF" => e.defense = v,
                "ACC" => e.accuracy = v,
                "EVA" => e.evasion = v,
                "FOOD_RATTP" => e.ranged_attack_percent.0 = u,
                "FOOD_RATT_CAP" => e.ranged_attack_percent.1 = u,
                "FOOD_RACCP" => e.ranged_accuracy_percent.0 = u,
                "FOOD_RACC_CAP" => e.ranged_accuracy_percent.1 = u,
                "FOOD_MACCP" => e.magic_accuracy_percent.0 = u,
                "FOOD_MACC_CAP" => e.magic_accuracy_percent.1 = u,
                "SYNTH_SUCCESS_RATE" => e.craft.success = u.min(99) as u8,
                "SYNTH_HQ_RATE" => e.craft.quality = u.min(99) as u8,
                "SYNTH_MATERIAL_LOSS" => e.craft.loss = u.min(99) as u8,
                "SYNTH_SKILL_GAIN" => e.craft.gain = u.min(99) as u8,
                "FISHING_SKILL_GAIN" => e.craft.fishing = u.min(99) as u8,
                n => match Mod::decode(n).map_err(|_| bad())? {
                    Some(m) => more.push((m, i32::from(v))),
                    None => applied -= 1,
                },
            }
        }
        out.push(Food {
            item,
            name: f[1],
            seconds,
            effects: e,
            more,
            applied,
            mods,
        });
    }
    Ok(out)
}

/// The harmful effect LandSandBoat calls `name`.
pub(crate) fn cure(name: &str) -> Option<Cure> {
    use crate::friendly_afflictions::Effect as A;
    Some(match name {
        "poison" => Cure::Affliction(A::Poison),
        "paralysis" => Cure::Affliction(A::Paralyze),
        "blindness" => Cure::Affliction(A::Blind),
        "silence" => Cure::Affliction(A::Silence),
        n => Cure::Status(
            *crate::monster_skills::Status::ALL
                .iter()
                .find(|s| s.lsb_name() == n)?,
        ),
    })
}

fn parse_medicines() -> Result<Vec<Medicine>, String> {
    let mut out: Vec<Medicine> = Vec::new();
    for f in body(MEDICINES, "item\tname\thp\tmp\tcures")? {
        let bad = || format!("medicine row: {}", f.join("\t"));
        let item: u16 = f[0].parse().map_err(|_| bad())?;
        let cures = if f[4] == "-" {
            Vec::new()
        } else {
            f[4].split(',')
                .map(|c| cure(c).ok_or_else(bad))
                .collect::<Result<Vec<_>, _>>()?
        };
        let m = Medicine {
            item,
            name: f[1],
            hp: f[2].parse().map_err(|_| bad())?,
            mp: f[3].parse().map_err(|_| bad())?,
            cures,
        };
        if (m.hp == 0 && m.mp == 0 && m.cures.is_empty())
            || out.iter().any(|o| o.item == item)
            || !crate::crafting::satchel_item(item)
        {
            return Err(bad());
        }
        out.push(m);
    }
    Ok(out)
}

struct Tables {
    foods: Vec<Food>,
    medicines: Vec<Medicine>,
}
fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| Tables {
        foods: parse_foods().expect("valid food table"),
        medicines: parse_medicines().expect("valid medicine table"),
    })
}
pub fn validate_definition() -> Result<(), String> {
    parse_foods()?;
    parse_medicines().map(|_| ())
}
pub fn foods() -> &'static [Food] {
    &tables().foods
}
pub fn medicines() -> &'static [Medicine] {
    &tables().medicines
}
/// The rations the books of Fields and Grounds of Valor hand over
/// (`crate::side_systems::valor`): eaten on the spot, never carried, so their
/// numbers are the engine's own and no item's. The first four are in both
/// books, the rest in the Grounds'.
pub fn rations() -> &'static [Food] {
    static T: OnceLock<Vec<Food>> = OnceLock::new();
    T.get_or_init(|| {
        let ration = |n: u16, name, effects, more: Vec<(Mod, i32)>| Food {
            item: 0xff00 + n,
            name,
            seconds: 1800,
            effects,
            more,
            applied: 1,
            mods: 1,
        };
        let stat = |i: usize, v: i16| {
            let mut a = [0; 7];
            a[i] = v;
            a
        };
        let none = Effects::default();
        vec![
            ration(
                1,
                "Dried Meat",
                Effects {
                    attributes: stat(0, 4),
                    attack_percent: (22, 63),
                    ..none
                },
                vec![],
            ),
            ration(
                2,
                "Salted Fish",
                Effects {
                    attributes: stat(2, 2),
                    defense_percent: (30, 86),
                    ..none
                },
                vec![],
            ),
            ration(
                3,
                "Hard Cookie",
                Effects {
                    attributes: stat(4, 4),
                    mp: 30,
                    ..none
                },
                vec![],
            ),
            ration(
                4,
                "Instant Noodles",
                Effects {
                    attributes: stat(2, 1),
                    hp_percent: (27, 75),
                    ..none
                },
                vec![(Mod::StoreTp, 5)],
            ),
            ration(
                5,
                "Dried Agaricus",
                Effects {
                    attributes: stat(5, 4),
                    ..none
                },
                vec![],
            ),
            ration(
                6,
                "Instant Rice",
                Effects {
                    attributes: stat(6, 6),
                    ..none
                },
                vec![],
            ),
        ]
    })
}
/// The food of a satchel item (the table is sorted by item), or a ration.
pub fn food(item: u16) -> Option<&'static Food> {
    if let Some(r) = rations().iter().find(|r| r.item == item) {
        return Some(r);
    }
    let foods = foods();
    foods
        .binary_search_by_key(&item, |f| f.item)
        .ok()
        .map(|i| &foods[i])
        .filter(|f| crate::crafting::satchel_item(f.item))
}
pub fn medicine(item: u16) -> Option<&'static Medicine> {
    medicines().iter().find(|m| m.item == item)
}
/// Whether a satchel item can be used (eaten or drunk).
pub fn usable(item: u16) -> bool {
    food(item).is_some() || medicine(item).is_some()
}

pub const RECORD_SIZE: usize = 8;
const VERSION: u8 = 1;

/// The meal a character is under: its food and the 60 Hz ticks left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Meal {
    item: u16,
    remaining: u32,
}

impl Meal {
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
    pub fn active(self) -> bool {
        self.remaining > 0
    }
    pub fn item(self) -> Option<u16> {
        self.active().then_some(self.item)
    }
    pub fn remaining(self) -> u32 {
        self.remaining
    }
    /// Begin the meal of `food` (replacing nothing: callers check
    /// [`Meal::active`]).
    pub fn eat(food: &Food) -> Self {
        Self {
            item: food.item,
            remaining: food.seconds.saturating_mul(60),
        }
    }
    /// One 60 Hz tick; `true` when the meal ends on it.
    pub fn tick(&mut self) -> bool {
        if self.remaining == 0 {
            return false;
        }
        self.remaining -= 1;
        if self.remaining == 0 {
            self.item = 0;
            return true;
        }
        false
    }
    /// The effects while it lasts.
    pub fn effects(self) -> Option<&'static Effects> {
        food(self.item()?).map(|f| &f.effects)
    }
    /// What it adds to a modifier the worn gear can have too.
    pub fn modifier(self, m: Mod) -> i32 {
        self.item().and_then(food).map_or(0, |f| {
            f.more
                .iter()
                .filter(|(have, _)| *have == m)
                .map(|(_, v)| v)
                .sum()
        })
    }
    /// What it does for a synthesis.
    pub fn craft(self) -> Craft {
        self.effects().map(|e| e.craft).unwrap_or_default()
    }
    pub fn validate(self) -> Result<(), String> {
        let ok = if self.remaining == 0 {
            self.item == 0
        } else {
            food(self.item).is_some_and(|f| self.remaining <= f.seconds.saturating_mul(60))
        };
        if ok {
            Ok(())
        } else {
            Err("Invalid meal".into())
        }
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[0] = VERSION;
        b[2..4].copy_from_slice(&self.item.to_le_bytes());
        b[4..8].copy_from_slice(&self.remaining.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: [u8; RECORD_SIZE] = b.try_into().map_err(|_| "Wrong meal record extent")?;
        if b[0] != VERSION || b[1] != 0 {
            return Err("Unknown meal record".into());
        }
        let meal = Self {
            item: u16::from_le_bytes([b[2], b[3]]),
            remaining: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
        };
        meal.validate()?;
        Ok(meal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_food_tells_what_it_gives() {
        assert_eq!(
            food(4381).unwrap().labels(),
            ["STR +5", "AGI +1", "INT -2", "Attack +22% (max. 60)"]
        );
    }

    #[test]
    fn the_tables_parse_and_join_the_crafting_items() {
        validate_definition().unwrap();
        assert_eq!(foods().len(), 660);
        assert_eq!(medicines().len(), 22);
        // Meat Jerky: STR +3, INT -1, attack +23 % up to 30, 30 minutes.
        let jerky = food(4376).unwrap();
        assert_eq!((jerky.name, jerky.seconds), ("strip_of_meat_jerky", 1800));
        assert_eq!(jerky.effects.attributes, [3, 0, 0, 0, -1, 0, 0]);
        assert_eq!(jerky.effects.attack_percent, (23, 30));
        assert_eq!((jerky.applied, jerky.mods), (4, 4));
        // Apple Pie: MP +25, AGI -1, INT +3.
        let pie = food(4413).unwrap();
        assert_eq!(pie.effects.mp, 25);
        assert_eq!(pie.effects.attributes, [0, 0, 0, -1, 3, 0, 0]);
        // Rice Ball: HP while healing, an effect it shares with gear.
        let rice = food(4405).unwrap();
        assert_eq!((rice.effects.hp, rice.applied), (10, rice.mods));
        assert_eq!(rice.more, [(Mod::RestHp, 1)]);
        assert_eq!(Meal::eat(rice).modifier(Mod::RestHp), 1);
        assert_eq!(Meal::default().modifier(Mod::RestHp), 0);
        let rusk = food(5784).unwrap().effects.craft;
        assert_eq!((rusk.quality, rusk.loss), (3, 6));
        // Every modifier does something, and every shared one has its words.
        let idle: i32 = foods().iter().map(|f| i32::from(f.mods - f.applied)).sum();
        assert_eq!(idle, 0);
        for (m, _) in foods().iter().flat_map(|f| &f.more) {
            assert_ne!(words(*m), m.name(), "{m:?}");
        }
        // Every food is a crafting item; most take effect in full.
        assert!(foods().iter().all(|f| f.mods > 0 && f.applied <= f.mods));
        let full = foods().iter().filter(|f| f.applied == f.mods).count();
        assert!(full >= 650, "{full}");
        assert!(foods().iter().filter(|f| f.applied > 0).count() > 600);
        assert_eq!(food(4112), None);
        // Potions, ethers, the Remedy and the Panacea.
        let potion = medicine(4112).unwrap();
        assert_eq!((potion.hp, potion.mp, potion.cures.len()), (50, 0, 0));
        assert_eq!(medicine(4132).unwrap().mp, 50);
        assert_eq!(medicine(4155).unwrap().cures.len(), 5);
        assert_eq!(medicine(4149).unwrap().cures.len(), 11);
        assert!(usable(4376) && usable(4112) && !usable(4096));
    }

    #[test]
    fn percent_bonuses_stop_at_their_caps() {
        assert_eq!(Effects::percent(100, (23, 30)), 123);
        assert_eq!(Effects::percent(400, (23, 30)), 430);
        assert_eq!(Effects::percent(400, (0, 0)), 400);
        assert_eq!(Effects::flat(10, -20), 0);
        assert_eq!(Effects::flat(10, 5), 15);
        assert_eq!(Effects::resource(1000, (10, 50), 20), 1070);
        assert_eq!(Effects::resource(5, (0, 0), -20), 1);
        assert_eq!(Effects::resource(9990, (0, 0), 30), 9999);
    }

    #[test]
    fn a_meal_lasts_its_time_and_round_trips() {
        let jerky = food(4376).unwrap();
        let mut meal = Meal::eat(jerky);
        assert!(meal.active() && meal.item() == Some(4376));
        assert_eq!(meal.remaining(), 1800 * 60);
        assert_eq!(meal.effects(), Some(&jerky.effects));
        assert_eq!(Meal::decode(&meal.encode()).unwrap(), meal);
        assert!(Meal::default().is_default() && !Meal::default().active());
        assert_eq!(
            Meal::decode(&Meal::default().encode()).unwrap(),
            Meal::default()
        );
        for _ in 0..1800 * 60 - 1 {
            assert!(!meal.tick());
        }
        assert!(meal.tick());
        assert!(meal.is_default() && meal.effects().is_none() && !meal.tick());
        // Refused: an unknown food, too long a time, a leftover item.
        let mut b = Meal::eat(jerky).encode();
        b[2..4].copy_from_slice(&4112u16.to_le_bytes());
        assert!(Meal::decode(&b).is_err());
        let mut b = Meal::eat(jerky).encode();
        b[4..8].copy_from_slice(&(1800u32 * 60 + 1).to_le_bytes());
        assert!(Meal::decode(&b).is_err());
        let mut b = Meal::default().encode();
        b[2] = 1;
        assert!(Meal::decode(&b).is_err());
        b = Meal::default().encode();
        b[0] = 2;
        assert!(Meal::decode(&b).is_err());
    }
}
