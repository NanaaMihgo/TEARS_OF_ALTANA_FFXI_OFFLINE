//! re796: the Geomancer's Indi- and Geo- spells (post-75 phase 3, second
//! slice).
//!
//! The sixty spells, their levels, MP, cast and recast times, magic effect
//! files, status effects, ally/enemy targets, luopan models, aura colours and
//! potency rows are LandSandBoat data (`content/lsb/geomancy.tsv`, GPL-3.0-or-later;
//! `sql/spell_list.sql` and the data rows of `job_utils/geomancer.lua`). The
//! rules below re-express LandSandBoat's behaviour in the engine's own terms
//! (no script was copied):
//! - a spell is learned by job level (no scroll), as LandSandBoat's GEO
//!   learns them;
//! - an Indi- spell puts an aura on the caster for 180 s; a Geo- spell
//!   places a luopan (main Geomancer only, one at a time) whose aura lasts
//!   while it has HP;
//! - potency is linear in the combined Geomancy + Handbell skill from the
//!   row's `min` (skill 0) to `max` (at `skill`), clamped. re801: the
//!   combined skill is the trained Geomancy and Handbell skills plus gear
//!   (`expansion_gear`); `skill` below is the grade cap a career keeps until
//!   its first Geomancy cast adopts the skill record;
//! - the luopan holds `250 * level / 15` HP and loses `level / 4` HP every
//!   3 s (LandSandBoat `CalculateLuopanStats`, `spawnLuopan`);
//! - an aura reaches 6 m around its holder (LandSandBoat's aura range;
//!   Widened Compass adds 6.25 m) and pulses every 3 s.
use crate::jobs::{Career, Job};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/geomancy.tsv");

/// The host clock runs at 60 ticks per second.
pub const TICKS_PER_SECOND: u64 = 60;
/// An aura pulses every 3 s (LandSandBoat's COLURE_ACTIVE tick).
pub const PULSE_TICKS: u64 = 3 * TICKS_PER_SECOND;
/// An Indi- aura lasts 180 s (LandSandBoat `doIndiSpell`).
pub const INDI_TICKS: u64 = 180 * TICKS_PER_SECOND;
/// The aura radius in metres (LandSandBoat: 6 yalms plus AURA_SIZE / 100).
pub const AURA_RADIUS: f32 = 6.0;
/// Widened Compass sets AURA_SIZE 625 (+6.25).
pub const WIDENED_RADIUS: f32 = 6.0 + 6.25;
/// The Geomancy skill grade (LandSandBoat `data/skills.yaml`: geo c).
pub const SKILL_GRADE: &str = "C";
/// The combined skill cap of LandSandBoat's potency rule.
pub const SKILL_LIMIT: u16 = 900;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Indi,
    Geo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Element {
    Fire,
    Ice,
    Wind,
    Earth,
    Thunder,
    Water,
    Light,
    Dark,
}
impl Element {
    pub const ALL: [Self; 8] = [
        Self::Fire,
        Self::Ice,
        Self::Wind,
        Self::Earth,
        Self::Thunder,
        Self::Water,
        Self::Light,
        Self::Dark,
    ];
    fn key(self) -> &'static str {
        match self {
            Self::Fire => "fire",
            Self::Ice => "ice",
            Self::Wind => "wind",
            Self::Earth => "earth",
            Self::Thunder => "thunder",
            Self::Water => "water",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Fire => "Fire",
            Self::Ice => "Ice",
            Self::Wind => "Wind",
            Self::Earth => "Earth",
            Self::Thunder => "Lightning",
            Self::Water => "Water",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
    pub fn code(self) -> u8 {
        self as u8
    }
    pub fn decode(code: u8) -> Option<Self> {
        Self::ALL.get(usize::from(code)).copied()
    }
}

/// The status a Geomancy aura grants or imposes (LandSandBoat's GEO_
/// effects).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Effect {
    Regen,
    Poison,
    Refresh,
    Haste,
    Str,
    Dex,
    Vit,
    Agi,
    Int,
    Mnd,
    Chr,
    Attack,
    Defense,
    MagicAttack,
    MagicDefense,
    Accuracy,
    Evasion,
    MagicAccuracy,
    MagicEvasion,
    AttackDown,
    DefenseDown,
    MagicAttackDown,
    MagicDefenseDown,
    AccuracyDown,
    EvasionDown,
    MagicAccuracyDown,
    MagicEvasionDown,
    Slow,
    Paralysis,
    Weight,
}
impl Effect {
    /// LandSandBoat's geoModMultiplier in tenths (job_utils/geomancer.lua's
    /// potencyData rows): what one point of "Geomancy +N" adds.
    pub fn bonus_multiplier_tenths(self) -> u16 {
        BONUS_MULTIPLIERS
            .iter()
            .find(|(key, _)| Self::from_key(key) == Some(self))
            .map_or(0, |(_, m)| *m)
    }
    fn from_key(key: &str) -> Option<Self> {
        Some(match key {
            "geo_regen" => Self::Regen,
            "geo_poison" => Self::Poison,
            "geo_refresh" => Self::Refresh,
            "geo_haste" => Self::Haste,
            "geo_str_boost" => Self::Str,
            "geo_dex_boost" => Self::Dex,
            "geo_vit_boost" => Self::Vit,
            "geo_agi_boost" => Self::Agi,
            "geo_int_boost" => Self::Int,
            "geo_mnd_boost" => Self::Mnd,
            "geo_chr_boost" => Self::Chr,
            "geo_attack_boost" => Self::Attack,
            "geo_defense_boost" => Self::Defense,
            "geo_magic_atk_boost" => Self::MagicAttack,
            "geo_magic_def_boost" => Self::MagicDefense,
            "geo_accuracy_boost" => Self::Accuracy,
            "geo_evasion_boost" => Self::Evasion,
            "geo_magic_acc_boost" => Self::MagicAccuracy,
            "geo_magic_evasion_boost" => Self::MagicEvasion,
            "geo_attack_down" => Self::AttackDown,
            "geo_defense_down" => Self::DefenseDown,
            "geo_magic_atk_down" => Self::MagicAttackDown,
            "geo_magic_def_down" => Self::MagicDefenseDown,
            "geo_accuracy_down" => Self::AccuracyDown,
            "geo_evasion_down" => Self::EvasionDown,
            "geo_magic_acc_down" => Self::MagicAccuracyDown,
            "geo_magic_evasion_down" => Self::MagicEvasionDown,
            "geo_slow" => Self::Slow,
            "geo_paralysis" => Self::Paralysis,
            "geo_weight" => Self::Weight,
            _ => return None,
        })
    }
    /// An aura that works on the holder's enemies.
    pub fn hostile(self) -> bool {
        matches!(
            self,
            Self::Poison
                | Self::AttackDown
                | Self::DefenseDown
                | Self::MagicAttackDown
                | Self::MagicDefenseDown
                | Self::AccuracyDown
                | Self::EvasionDown
                | Self::MagicAccuracyDown
                | Self::MagicEvasionDown
                | Self::Slow
                | Self::Paralysis
                | Self::Weight
        )
    }
    /// The attribute a stat aura raises (STR..CHR: 0..6).
    pub fn attribute(self) -> Option<usize> {
        Some(match self {
            Self::Str => 0,
            Self::Dex => 1,
            Self::Vit => 2,
            Self::Agi => 3,
            Self::Int => 4,
            Self::Mnd => 5,
            Self::Chr => 6,
            _ => return None,
        })
    }
}

/// One LandSandBoat Geomancy spell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spell {
    /// The client spell id (768-827).
    pub id: u16,
    /// The owned English name ("Indi-Regen", "Geo-STR").
    pub name: &'static str,
    pub kind: Kind,
    pub level: u8,
    pub element: Element,
    pub mp: u16,
    pub cast_ms: u32,
    pub recast_ms: u32,
    /// The magic effect file `2800 + animation` (`g_ri`, `g_po` ...).
    pub animation: u16,
    pub effect: Effect,
    /// Geo-: the luopan's model id; Indi-: the aura colour (0-15).
    pub look: u16,
    /// Potency at combined skill 0 and at `skill`, in tenths.
    pub min_tenths: u16,
    pub max_tenths: u16,
    pub skill: u16,
}
impl Spell {
    pub fn cast_ticks(self) -> u64 {
        u64::from(self.cast_ms) * TICKS_PER_SECOND / 1000
    }
    pub fn recast_ticks(self) -> u64 {
        u64::from(self.recast_ms) * TICKS_PER_SECOND / 1000
    }
    /// The potency (tenths) at a combined skill, LandSandBoat's linear rule
    /// clamped to the row.
    pub fn potency_tenths(self, skill: u16) -> u16 {
        let skill = u32::from(skill.min(SKILL_LIMIT).min(self.skill));
        let span = u32::from(self.max_tenths - self.min_tenths);
        (u32::from(self.min_tenths) + skill * span / u32::from(self.skill.max(1))) as u16
    }
}

fn tenths(text: &str) -> Result<u16, String> {
    let (whole, frac) = text.split_once('.').unwrap_or((text, "0"));
    let whole: u16 = whole.parse().map_err(|_| "Invalid potency")?;
    let frac: u16 = frac
        .get(..1)
        .unwrap_or("0")
        .parse()
        .map_err(|_| "Invalid potency")?;
    Ok(whole * 10 + frac)
}

/// The owned display name of a LandSandBoat key (`indi-str` -> `Indi-STR`).
fn display(key: &str) -> Option<&'static str> {
    let (kind, rest) = key.split_once('-')?;
    let kind = match kind {
        "indi" => "Indi-",
        "geo" => "Geo-",
        _ => return None,
    };
    let rest = if matches!(rest, "str" | "dex" | "vit" | "agi" | "int" | "mnd" | "chr") {
        rest.to_ascii_uppercase()
    } else {
        let mut c = rest.chars();
        let first = c.next()?.to_ascii_uppercase();
        std::iter::once(first).chain(c).collect()
    };
    Some(Box::leak(format!("{kind}{rest}").into_boxed_str()))
}

fn parse(source: &'static str) -> Result<Vec<Spell>, String> {
    let mut lines = source.lines().filter(|l| !l.starts_with('#'));
    if lines.next()
        != Some("id\tname\tkind\tlevel\telement\tmp\tcast\trecast\tanimation\teffect\ttarget\tlook\tmin\tmax\tskill")
    {
        return Err("Unknown geomancy header".into());
    }
    let mut out: Vec<Spell> = Vec::new();
    for line in lines {
        let f: Vec<&'static str> = line.split('\t').collect();
        if f.len() != 15 {
            return Err("Malformed geomancy row".into());
        }
        let kind = match f[2] {
            "indi" => Kind::Indi,
            "geo" => Kind::Geo,
            _ => return Err("Unknown geomancy kind".into()),
        };
        let effect = Effect::from_key(f[9]).ok_or("Unknown geomancy effect")?;
        let hostile = match f[10] {
            "allies" => false,
            "enemies" => true,
            _ => return Err("Unknown geomancy target".into()),
        };
        if hostile != effect.hostile() {
            return Err(format!("Geomancy row {} target disagrees", f[1]));
        }
        let spell = Spell {
            id: f[0].parse().map_err(|_| "Invalid geomancy id")?,
            name: display(f[1]).ok_or("Invalid geomancy name")?,
            kind,
            level: f[3].parse().map_err(|_| "Invalid geomancy level")?,
            element: Element::ALL
                .into_iter()
                .find(|e| e.key() == f[4])
                .ok_or("Unknown geomancy element")?,
            mp: f[5].parse().map_err(|_| "Invalid geomancy MP")?,
            cast_ms: f[6].parse().map_err(|_| "Invalid geomancy cast")?,
            recast_ms: f[7].parse().map_err(|_| "Invalid geomancy recast")?,
            animation: f[8].parse().map_err(|_| "Invalid geomancy animation")?,
            effect,
            look: f[11].parse().map_err(|_| "Invalid geomancy look")?,
            min_tenths: tenths(f[12])?,
            max_tenths: tenths(f[13])?,
            skill: f[14].parse().map_err(|_| "Invalid geomancy skill")?,
        };
        if !(768..=827).contains(&spell.id)
            || !(1..=99).contains(&spell.level)
            || spell.max_tenths < spell.min_tenths
            || spell.skill == 0
            || out.iter().any(|s| s.id == spell.id)
            || (kind == Kind::Geo && !LUOPAN_MODELS.contains(&spell.look))
            || (kind == Kind::Indi && spell.look > 15)
        {
            return Err(format!("Invalid geomancy row {}", f[1]));
        }
        out.push(spell);
    }
    if out.len() != 60 {
        return Err("Geomancy table must hold sixty spells".into());
    }
    Ok(out)
}

pub fn spells() -> &'static [Spell] {
    static DATA: OnceLock<Result<Vec<Spell>, String>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE))
        .as_ref()
        .map(|v| v.as_slice())
        .expect("bundled geomancy table")
}

pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

/// The spell at table index `index` (the intent's byte).
pub fn spell(index: u8) -> Option<&'static Spell> {
    spells().get(usize::from(index))
}

pub fn index_of(id: u16) -> Option<u8> {
    spells().iter().position(|s| s.id == id).map(|i| i as u8)
}

pub fn by_name(name: &str) -> Option<&'static Spell> {
    spells().iter().find(|s| s.name == name)
}

/// The eight luopan models (LandSandBoat `luopanModels`): fire 2850 ... light
/// 2856, dark 2865. Owned monster model slot 51795 + (model - 1500).
pub const LUOPAN_MODELS: [u16; 8] = [2850, 2851, 2852, 2853, 2854, 2855, 2856, 2865];

/// The Geomancer level that casts `kind` for this career: Indi- spells from
/// the main or the support job, Geo- spells main Geomancer only.
pub fn caster_level(career: Career, kind: Kind) -> Option<u8> {
    let rules = crate::job_content::rules_for(career).ok()?;
    if career.main() == Some(Job::Geomancer) {
        return career.progress(Job::Geomancer, rules).ok().map(|p| p.level);
    }
    if kind == Kind::Geo {
        return None;
    }
    match career.support_level_for_selected(rules) {
        Ok(Some((Job::Geomancer, level))) => Some(level),
        _ => None,
    }
}

/// Whether the career knows `spell` (learned by level).
pub fn knows(career: Career, spell: &Spell) -> bool {
    caster_level(career, spell.kind).is_some_and(|l| l >= spell.level)
}

/// LandSandBoat's geoModMultiplier (tenths) per effect key (re801).
const BONUS_MULTIPLIERS: [(&str, u16); 30] = [
    ("geo_regen", 20),
    ("geo_poison", 30),
    ("geo_refresh", 10),
    ("geo_str_boost", 20),
    ("geo_dex_boost", 20),
    ("geo_vit_boost", 20),
    ("geo_agi_boost", 20),
    ("geo_int_boost", 20),
    ("geo_mnd_boost", 20),
    ("geo_chr_boost", 20),
    ("geo_attack_boost", 27),
    ("geo_defense_boost", 46),
    ("geo_magic_atk_boost", 30),
    ("geo_magic_def_boost", 40),
    ("geo_accuracy_boost", 50),
    ("geo_evasion_boost", 50),
    ("geo_magic_acc_boost", 50),
    ("geo_magic_evasion_boost", 60),
    ("geo_attack_down", 46),
    ("geo_defense_down", 27),
    ("geo_magic_atk_down", 40),
    ("geo_magic_def_down", 30),
    ("geo_accuracy_down", 60),
    ("geo_evasion_down", 50),
    ("geo_magic_acc_down", 60),
    ("geo_magic_evasion_down", 50),
    ("geo_slow", 5),
    ("geo_paralysis", 10),
    ("geo_weight", 11),
    ("geo_haste", 11),
];
/// The combined Geomancy (+ Handbell) skill at a Geomancer level.
pub fn skill(level: u8) -> u16 {
    crate::melee_skills::grade_cap(SKILL_GRADE, level)
}

/// The luopan's maximum HP at the caster's level.
pub fn luopan_max_hp(level: u8) -> u16 {
    (250 * u32::from(level) / 15) as u16
}

/// The luopan's HP loss per 3 s pulse at the caster's level.
pub fn luopan_drain(level: u8) -> u16 {
    u16::from(level / 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sixty_lsb_spells_parse_with_their_levels_and_models() {
        validate_definition().unwrap();
        let regen = by_name("Indi-Regen").unwrap();
        assert_eq!(
            (regen.id, regen.level, regen.mp, regen.animation),
            (768, 15, 37, 861)
        );
        assert_eq!(regen.effect, Effect::Regen);
        let fury = by_name("Geo-Fury").unwrap();
        assert_eq!((fury.kind, fury.level, fury.look), (Kind::Geo, 38, 2850));
        assert_eq!(by_name("Indi-STR").unwrap().effect, Effect::Str);
        assert!(by_name("Geo-Frailty").unwrap().effect.hostile());
        assert_eq!(by_name("Indi-Poison").unwrap().level, 1);
        assert_eq!(spells().iter().filter(|s| s.kind == Kind::Geo).count(), 30);
        // Every Geo- spell shares its Indi- twin's effect file.
        for geo in spells().iter().filter(|s| s.kind == Kind::Geo) {
            let indi = spells()
                .iter()
                .find(|s| s.kind == Kind::Indi && s.effect == geo.effect)
                .unwrap();
            assert_eq!(indi.animation, geo.animation, "{}", geo.name);
            assert_eq!(indi.id + 30, geo.id);
        }
        // LandSandBoat's potency rule: Geo-Fury 4.6 at skill 0, 34.7 at 900.
        assert_eq!(fury.potency_tenths(0), 46);
        assert_eq!(fury.potency_tenths(900), 347);
        assert_eq!(fury.potency_tenths(2000), 347);
        assert_eq!(luopan_max_hp(99), 1650);
        assert_eq!(luopan_drain(99), 24);
        assert!(skill(99) > skill(50));
        assert!(parse("bad").is_err());
    }
}
