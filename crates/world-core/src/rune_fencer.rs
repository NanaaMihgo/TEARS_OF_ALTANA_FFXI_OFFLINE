//! re796: the Rune Fencer's runes, wards and effusions (post-75 phase 3,
//! second slice).
//!
//! Every number is LandSandBoat's (`scripts/globals/job_utils/rune_fencer.lua`
//! and the ability rows of `sql/abilities.sql`, read as data; no script was
//! copied), re-expressed in the engine's terms:
//! - a rune (Ignis ... Tenebrae) lasts 300 s and holds `floor(49 * level /
//!   99 + 5.5)` points of resistance to the element it opposes (Ignis: ice,
//!   Gelus: wind, Flabra: earth, Tellus: lightning, Sulpor: water, Unda: fire,
//!   Lux: dark, Tenebrae: light); a Rune Fencer holds one rune below level 35,
//!   two from 35 and three from 65, and a new rune past the limit replaces the
//!   one with the least time left;
//! - the engine's resistance system is the barspell rule (a barspell takes a
//!   quarter off its element's damage). Its scale for rune points is engine
//!   policy: half a percent per point, so one level-99 rune (54) takes 27%
//!   and the total is capped at 75%;
//! - Vallation (120 s) and Valiance (180 s) take a further 15% off each held
//!   rune's opposed element; Liement (10 s) absorbs it instead; Pflug
//!   (120 s) adds 15 (10 as a support job) status resistance per rune;
//!   Battuta (90 s) adds 36% parry and deals `6 * runes` damage to a parried
//!   attacker; Swipe and Lunge strike with one rune or every rune for
//!   `skill * (0.50 + 0.25 * strength)`, spending the runes; Gambit (60 s)
//!   and Rayke (27 s) spend every rune to weaken the target to those
//!   elements (Gambit +10% magic damage taken per rune, Rayke one resistance
//!   rank, read as +15% per rune); Vivacious Pulse restores `10 + divine
//!   skill / 2` HP plus half the stat each held rune names;
//! - Swordplay (120 s): accuracy and evasion +3, rising 3 every 3 s to 60;
//!   One for All (30 s): a shield of 20% of maximum HP against magic damage;
//!   Elemental Sforzo (30 s): no magic damage; Embolden (60 s): the next
//!   enhancing spell at 150% potency and half duration (Foil is the only one
//!   the engine scales; the shared catalog has no potency hook).
//! - Odyllic Subterfuge has no LandSandBoat script: its strength (the target's
//!   magic attack -40% for 30 s) is engine-authored and documented as such.
use crate::geomancy::Element;

/// A rune lasts 300 s (LandSandBoat `applyRuneEnhancement`).
pub const RUNE_TICKS: u64 = 300 * crate::geomancy::TICKS_PER_SECOND;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rune {
    Ignis,
    Gelus,
    Flabra,
    Tellus,
    Sulpor,
    Unda,
    Lux,
    Tenebrae,
}
impl Rune {
    pub const ALL: [Self; 8] = [
        Self::Ignis,
        Self::Gelus,
        Self::Flabra,
        Self::Tellus,
        Self::Sulpor,
        Self::Unda,
        Self::Lux,
        Self::Tenebrae,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Ignis => "Ignis",
            Self::Gelus => "Gelus",
            Self::Flabra => "Flabra",
            Self::Tellus => "Tellus",
            Self::Sulpor => "Sulpor",
            Self::Unda => "Unda",
            Self::Lux => "Lux",
            Self::Tenebrae => "Tenebrae",
        }
    }
    /// The rune's own element (Swipe and Lunge strike with it).
    pub fn element(self) -> Element {
        Element::ALL[self as usize]
    }
    /// The element whose damage the rune resists (LandSandBoat's SDT map).
    pub fn resists(self) -> Element {
        match self {
            Self::Ignis => Element::Ice,
            Self::Gelus => Element::Wind,
            Self::Flabra => Element::Earth,
            Self::Tellus => Element::Thunder,
            Self::Sulpor => Element::Water,
            Self::Unda => Element::Fire,
            Self::Lux => Element::Dark,
            Self::Tenebrae => Element::Light,
        }
    }
    /// The attribute Vivacious Pulse reads half of (Tenebrae: none, it
    /// restores MP instead). STR, DEX, VIT, AGI, INT, MND, CHR = 0..6.
    pub fn pulse_attribute(self) -> Option<usize> {
        (self != Self::Tenebrae).then_some(self as usize)
    }
    /// The owned client ability id (LandSandBoat 358-365).
    pub fn client(self) -> u16 {
        358 + self as u16
    }
    pub fn code(self) -> u8 {
        self as u8
    }
    pub fn decode(code: u8) -> Option<Self> {
        Self::ALL.get(usize::from(code)).copied()
    }
}

/// The level runes open at (LandSandBoat: Rune Enchantment 5).
pub const RUNE_LEVEL: u8 = 5;
/// The shared rune recast (LandSandBoat: 5 s).
pub const RUNE_RECAST_TICKS: u64 = 5 * crate::geomancy::TICKS_PER_SECOND;

/// A rune's resistance points at a Rune Fencer level.
pub fn rune_power(level: u8) -> u8 {
    ((49 * u32::from(level) * 2 / 99 + 11) / 2) as u8
}

/// How many runes a Rune Fencer level holds.
pub fn max_runes(level: u8) -> usize {
    match level {
        65.. => 3,
        35.. => 2,
        _ => 1,
    }
}

/// Engine policy: the percent of an element's damage the held rune points
/// take off (half a percent per point, at most 75).
pub fn resistance_percent(points: u16) -> u16 {
    (points / 2).min(75)
}

/// Vallation and Valiance: a further 15% per held rune against its element.
pub const WARD_PERCENT: u16 = 15;
/// Pflug: status resistance per rune (main Rune Fencer; 10 as support).
pub const PFLUG_MAIN: u8 = 15;
pub const PFLUG_SUPPORT: u8 = 10;
/// Battuta: parry chance bonus percent and spike damage per rune.
pub const BATTUTA_PARRY: u8 = 36;
pub const BATTUTA_SPIKES: u16 = 6;
/// Gambit: +10% magic damage taken per spent rune of its element.
pub const GAMBIT_PERCENT: u16 = 10;
/// Rayke: one resistance rank down per spent rune, read as +15% magic damage
/// taken of that element (engine policy for LandSandBoat's rank).
pub const RAYKE_PERCENT: u16 = 15;
/// Swordplay: accuracy and evasion start at 3, rise 3 per 3 s, cap 60.
pub const SWORDPLAY_START: u16 = 3;
pub const SWORDPLAY_STEP: u16 = 3;
pub const SWORDPLAY_CAP: u16 = 60;
/// Odyllic Subterfuge (engine-authored: no LandSandBoat script).
pub const ODYLLIC_PERCENT: u16 = 40;
/// Foil (LandSandBoat `enhancing_spell.lua`: base power 150, 30 s, decays 3
/// each 3 s). Engine policy: power / 10 is the percent chance a monster TP
/// move misses the caster.
pub const FOIL_POWER: u16 = 150;
pub const FOIL_DECAY: u16 = 3;
pub const FOIL_LEVEL: u8 = 58;
pub const FOIL_MP: u16 = 48;
pub const FOIL_CAST_TICKS: u64 = crate::geomancy::TICKS_PER_SECOND;
pub const FOIL_RECAST_TICKS: u64 = 45 * crate::geomancy::TICKS_PER_SECOND;
pub const FOIL_TICKS: u64 = 30 * crate::geomancy::TICKS_PER_SECOND;
/// Foil's client spell id and magic effect animation (2800 + 903).
pub const FOIL_SPELL: u16 = 840;
pub const FOIL_ANIMATION: u16 = 903;
/// RUN's divine magic grade (LandSandBoat `skills.yaml`: run b).
pub const DIVINE_GRADE: &str = "B";

/// Swipe/Lunge damage before resistances: LandSandBoat's
/// `skill * (0.50 + 0.25 * strength)`.
pub fn effusion_damage(skill: u16, strength: u16) -> u16 {
    (u32::from(skill) * (2 + u32::from(strength)) / 4).min(u32::from(u16::MAX)) as u16
}

/// Vivacious Pulse's HP before the runes' attribute halves.
pub fn pulse_base(divine: u16) -> u16 {
    10 + divine / 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rune_rules_are_landsandboats() {
        assert_eq!(rune_power(99), 54);
        assert_eq!(rune_power(5), 7);
        assert_eq!(rune_power(1), 5);
        assert_eq!(max_runes(34), 1);
        assert_eq!(max_runes(35), 2);
        assert_eq!(max_runes(65), 3);
        assert_eq!(Rune::Ignis.resists(), Element::Ice);
        assert_eq!(Rune::Unda.resists(), Element::Fire);
        assert_eq!(Rune::Tenebrae.element(), Element::Dark);
        assert_eq!(Rune::Lux.client(), 364);
        assert_eq!(resistance_percent(54), 27);
        assert_eq!(resistance_percent(500), 75);
        assert_eq!(effusion_damage(400, 1), 300);
        assert_eq!(effusion_damage(400, 3), 500);
        assert_eq!(pulse_base(300), 160);
        for r in Rune::ALL {
            assert_eq!(Rune::decode(r.code()), Some(r));
        }
        assert_eq!(Rune::decode(8), None);
    }
}
