//! Blue Mage spell-set job traits. Each set spell contributes trait points to
//! one trait; every 8 points of the same trait is one tier (cap IV). The
//! spell→(trait, points) table is BG-Wiki's Blue Mage spell list and Blue
//! Mage Job Traits page (community data, current client), cut to the retained
//! level-75 spells. What a tier is worth is LandSandBoat's
//! (`content/lsb/blue-trait-values.tsv`). Blue
//! Mage stays gated.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trait {
    AccuracyBonus,
    AttackBonus,
    AutoRefresh,
    AutoRegen,
    BeastKiller,
    ClearMind,
    ConserveMp,
    Counter,
    DefenseBonus,
    EvasionBonus,
    FastCast,
    LizardKiller,
    MagicAttackBonus,
    MaxHpBoost,
    MaxMpBoost,
    RapidShot,
    ResistSleep,
    StoreTp,
    UndeadKiller,
}
impl Trait {
    pub const ALL: [Self; 19] = [
        Self::AccuracyBonus,
        Self::AttackBonus,
        Self::AutoRefresh,
        Self::AutoRegen,
        Self::BeastKiller,
        Self::ClearMind,
        Self::ConserveMp,
        Self::Counter,
        Self::DefenseBonus,
        Self::EvasionBonus,
        Self::FastCast,
        Self::LizardKiller,
        Self::MagicAttackBonus,
        Self::MaxHpBoost,
        Self::MaxMpBoost,
        Self::RapidShot,
        Self::ResistSleep,
        Self::StoreTp,
        Self::UndeadKiller,
    ];
    fn index(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap()
    }
}

pub const POINTS_PER_TIER: u8 = 8;
pub const MAX_TIER: u8 = 4;

/// (spell name, trait, points).
pub const TABLE: [(&str, Trait, u8); 65] = {
    use Trait as T;
    [
        ("Dimensional Death", T::AccuracyBonus, 4),
        ("Frenetic Rip", T::AccuracyBonus, 4),
        ("Disseverment", T::AccuracyBonus, 4),
        ("Battle Dance", T::AttackBonus, 4),
        ("Uppercut", T::AttackBonus, 4),
        ("Death Scissors", T::AttackBonus, 4),
        ("Spinal Cleave", T::AttackBonus, 4),
        ("Temporal Shift", T::AttackBonus, 4),
        ("Stinking Gas", T::AutoRefresh, 1),
        ("Self-Destruct", T::AutoRefresh, 2),
        ("Frightful Roar", T::AutoRefresh, 2),
        ("Cold Wave", T::AutoRefresh, 1),
        ("Light of Penance", T::AutoRefresh, 2),
        ("Voracious Trunk", T::AutoRefresh, 3),
        ("Actinic Burst", T::AutoRefresh, 4),
        ("Plasma Charge", T::AutoRefresh, 4),
        ("Healing Breeze", T::AutoRegen, 4),
        ("Sheep Song", T::AutoRegen, 4),
        ("Sprout Smack", T::BeastKiller, 4),
        ("Wild Oats", T::BeastKiller, 4),
        ("Seedspray", T::BeastKiller, 4),
        ("1000 Needles", T::BeastKiller, 4),
        ("Poison Breath", T::ClearMind, 4),
        ("Soporific", T::ClearMind, 4),
        ("Venom Shell", T::ClearMind, 4),
        ("Awful Eye", T::ClearMind, 4),
        ("Filamented Hold", T::ClearMind, 4),
        ("Maelstrom", T::ClearMind, 4),
        ("Feather Tickle", T::ClearMind, 4),
        ("Corrosive Ooze", T::ClearMind, 4),
        ("Sandspray", T::ClearMind, 4),
        ("Warm-Up", T::ClearMind, 4),
        ("Lowing", T::ClearMind, 4),
        ("Mind Blast", T::ClearMind, 4),
        ("Chaotic Eye", T::ConserveMp, 4),
        ("Zephyr Mantle", T::ConserveMp, 4),
        ("Frost Breath", T::ConserveMp, 4),
        ("Enervation", T::Counter, 4),
        ("Asuran Claws", T::Counter, 4),
        ("Grand Slam", T::DefenseBonus, 4),
        ("Terror Touch", T::DefenseBonus, 4),
        ("Saline Coat", T::DefenseBonus, 4),
        ("Vertical Cleave", T::DefenseBonus, 4),
        ("Screwdriver", T::EvasionBonus, 4),
        ("Hysteric Barrage", T::EvasionBonus, 4),
        ("Bad Breath", T::FastCast, 4),
        ("Sub-zero Smash", T::FastCast, 4),
        ("Foot Kick", T::LizardKiller, 4),
        ("Claw Cyclone", T::LizardKiller, 4),
        ("Ram Charge", T::LizardKiller, 4),
        ("Cursed Sphere", T::MagicAttackBonus, 4),
        ("Sound Blast", T::MagicAttackBonus, 4),
        ("Eyes On Me", T::MagicAttackBonus, 4),
        ("Memento Mori", T::MagicAttackBonus, 4),
        ("Firespit", T::MagicAttackBonus, 4),
        ("Heat Breath", T::MagicAttackBonus, 4),
        ("Reactor Cool", T::MagicAttackBonus, 4),
        ("Magic Hammer", T::MagicAttackBonus, 4),
        ("Flying Hip Press", T::MaxHpBoost, 4),
        ("Body Slam", T::MaxHpBoost, 4),
        ("Frypan", T::MaxHpBoost, 4),
        ("Metallic Body", T::MaxMpBoost, 4),
        ("Mysterious Light", T::MaxMpBoost, 4),
        ("Hecatomb Wave", T::MaxMpBoost, 4),
        ("Feather Storm", T::RapidShot, 4),
    ]
};
/// The remaining table rows (kept separate to stay within one array).
pub const TABLE_REST: [(&str, Trait, u8); 11] = {
    use Trait as T;
    [
        ("Jet Stream", T::RapidShot, 4),
        ("Hydro Shot", T::RapidShot, 4),
        ("Pollen", T::ResistSleep, 4),
        ("Wild Carrot", T::ResistSleep, 4),
        ("Magic Fruit", T::ResistSleep, 4),
        ("Yawn", T::ResistSleep, 4),
        ("Exuviation", T::ResistSleep, 4),
        ("Sickle Slash", T::StoreTp, 4),
        ("Tail Slap", T::StoreTp, 4),
        ("Bludgeon", T::UndeadKiller, 4),
        ("Smite of Rage", T::UndeadKiller, 4),
    ]
};

fn rows() -> impl Iterator<Item = &'static (&'static str, Trait, u8)> {
    TABLE.iter().chain(TABLE_REST.iter())
}

/// Every row names a retained Blue Magic spell, at most once.
pub fn validate_definition() -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for (name, _, points) in rows() {
        if !crate::blue_catalog::BLUE_MAGIC
            .iter()
            .any(|s| s.name == *name)
            || !seen.insert(*name)
            || *points == 0
        {
            return Err(format!("Invalid Blue Mage trait row {name}"));
        }
    }
    Ok(())
}

/// Tiers earned from a set of spell natives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tiers([u8; 19]);
impl Tiers {
    pub fn from_set(natives: impl Iterator<Item = u16>) -> Self {
        let mut points = [0u16; 19];
        for native in natives {
            let Some(spell) = crate::blue_catalog::by_native(native) else {
                continue;
            };
            if let Some((_, t, p)) = rows().find(|(n, _, _)| *n == spell.name) {
                points[t.index()] += u16::from(*p);
            }
        }
        Self(points.map(|p| (p / u16::from(POINTS_PER_TIER)).min(u16::from(MAX_TIER)) as u8))
    }
    pub fn tier(self, t: Trait) -> u8 {
        self.0[t.index()]
    }
    /// What the set spells' tier of a trait is worth, by the client's trait
    /// id (`crate::trait_book`).
    pub fn value(self, id: u16) -> u16 {
        use crate::trait_book::id as book;
        if self.0.iter().all(|n| *n == 0) {
            return 0;
        }
        let t = match id {
            book::ACCURACY_BONUS => Trait::AccuracyBonus,
            book::ATTACK_BONUS => Trait::AttackBonus,
            book::AUTO_REFRESH => Trait::AutoRefresh,
            book::AUTO_REGEN => Trait::AutoRegen,
            book::BEAST_KILLER => Trait::BeastKiller,
            book::CONSERVE_MP => Trait::ConserveMp,
            book::COUNTER => Trait::Counter,
            book::DEFENSE_BONUS => Trait::DefenseBonus,
            book::EVASION_BONUS => Trait::EvasionBonus,
            book::FAST_CAST => Trait::FastCast,
            book::LIZARD_KILLER => Trait::LizardKiller,
            book::MAGIC_ATTACK => Trait::MagicAttackBonus,
            book::MAX_HP_BOOST => Trait::MaxHpBoost,
            book::MAX_MP_BOOST => Trait::MaxMpBoost,
            book::RAPID_SHOT => Trait::RapidShot,
            book::RESIST_SLEEP => Trait::ResistSleep,
            book::STORE_TP => Trait::StoreTp,
            book::UNDEAD_KILLER => Trait::UndeadKiller,
            _ => return 0,
        };
        crate::trait_book::blue_value(id, self.tier(t))
    }
    /// The Clear Mind rank of the set spells ([`crate::health::rest_mp`]).
    pub fn clear_mind(self) -> u8 {
        self.tier(Trait::ClearMind)
            .min(crate::health::BLUE_CLEAR_MIND)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn native(name: &str) -> u16 {
        crate::blue_catalog::BLUE_MAGIC
            .iter()
            .find(|s| s.name == name)
            .unwrap()
            .native
    }
    #[test]
    fn blue_trait_table_names_real_spells_and_pairs_make_a_tier() {
        validate_definition().unwrap();
        assert_eq!(rows().count(), 76);
        // One 4-point spell is half a tier; a pair is tier I.
        let one = Tiers::from_set([native("Battle Dance")].into_iter());
        assert_eq!(one.tier(Trait::AttackBonus), 0);
        let pair = Tiers::from_set([native("Battle Dance"), native("Uppercut")].into_iter());
        assert_eq!(pair.tier(Trait::AttackBonus), 1);
        assert_eq!(pair.value(crate::trait_book::id::ATTACK_BONUS), 10);
        // Auto Refresh sums uneven points: 1+2+2+3 = 8.
        let refresh = Tiers::from_set(
            [
                "Stinking Gas",
                "Self-Destruct",
                "Frightful Roar",
                "Voracious Trunk",
            ]
            .map(native)
            .into_iter(),
        );
        assert_eq!(refresh.tier(Trait::AutoRefresh), 1);
        assert_eq!(refresh.value(crate::trait_book::id::AUTO_REFRESH), 1);
    }
}
