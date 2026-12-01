//! Dual Wield trait (`docs/NINJA_CENSUS.md` consumer 5). A qualifying career
//! may hold a one-handed melee weapon in Sub. The shared melee round then
//! swings both hands (the existing paired strike at ticks 15 and 21), and
//! the cycle is the summed delay reduced by the trait.
//!
//! Authored offline policy, from community-documented ranks rather than
//! certified pre-2010 values: Ninja learns Dual Wield I/II/III/IV at levels
//! 10/25/45/65 (10/15/25/30% delay reduction), as main or support job. The
//! offhand strike reuses the round's main-hand damage. Ninja stays gated, so
//! ordinary careers never reach this below 76. Above 75 the main job's
//! LandSandBoat tiers (`content/lsb/traits-99.tsv`) apply: Ninja V at 85,
//! Thief 83/90/98 and Dancer 80.
use crate::{
    inventory::{Bag, Item},
    jobs::{Career, Job},
    loadout::Slot,
};

const RANKS: [(u8, u16); 4] = [(10, 10), (25, 15), (45, 25), (65, 30)];
/// The pair range the round's structural cycle validators already admit.
pub const MIN_CYCLE: u16 = 300;
pub const MAX_CYCLE: u16 =
    crate::campaign_timing::BASE_HAND_TO_HAND_DELAY + crate::campaign_timing::CESTI_DELAY;

fn level_reduction(level: u8) -> u16 {
    RANKS
        .iter()
        .rev()
        .find(|(required, _)| level >= *required)
        .map_or(0, |(_, percent)| *percent)
}

/// Delay reduction percent from Ninja as main or support job; 0 without it.
pub fn reduction(career: Career) -> u16 {
    let Ok(rules) = crate::job_content::rules_for(career) else {
        return 0;
    };
    let main = if career.main() == Some(Job::Ninja) {
        career.progress(Job::Ninja, rules).map_or(0, |p| p.level)
    } else {
        0
    };
    let sub = career
        .support_level_for_selected(rules)
        .ok()
        .flatten()
        .filter(|(job, _)| *job == Job::Ninja)
        .map_or(0, |(_, level)| level);
    let ninja = level_reduction(main.max(sub));
    // Above 75 the main job's retail tier (LandSandBoat's own values, as the
    // ranks above): Ninja's fifth, and Thief's and Dancer's, which the
    // engine first grants there.
    match career.main() {
        Some(job) => crate::post75_traits::retail_or(
            crate::post75_traits::id::DUAL_WIELD,
            job,
            crate::melee_skills::career_level(career),
            ninja,
        ),
        None => ninja,
    }
}

/// A one-handed, non-hand-to-hand melee weapon (structural; no job check).
pub fn offhand_weapon(item: Item) -> bool {
    crate::equipment::definition(item).is_some()
        && !crate::loadout::two_handed(Some(item))
        && !crate::midgame::is_hand_to_hand(item)
}

/// The Sub weapon may be held: the trait applies, the job/level can use the
/// weapon, and the main hand is also a one-handed weapon.
pub fn sub_allowed(career: Career, item: Item) -> bool {
    offhand_weapon(item) && reduction(career) > 0 && crate::equipment::allowed(career, item)
}

/// Both hands hold qualifying weapons under the trait.
pub fn paired(career: Career, bag: Bag) -> Option<(Item, Item)> {
    let main = bag.weapon.filter(|w| offhand_weapon(*w))?;
    let sub = bag.loadout.get(Slot::Sub).filter(|w| offhand_weapon(*w))?;
    (reduction(career) > 0).then_some((main, sub))
}

/// The paired round cycle: summed client delays reduced by the trait,
/// clamped to the admitted pair range.
pub fn cycle(career: Career, bag: Bag) -> Option<u16> {
    let (main, sub) = paired(career, bag)?;
    let delay = |i| crate::equipment::definition(i).map_or(0, |w| u32::from(w.client_delay));
    let summed = (delay(main) + delay(sub)) * u32::from(100 - reduction(career)) / 100;
    Some((summed as u16).clamp(MIN_CYCLE, MAX_CYCLE))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Levels 76-99: Ninja's fifth rank, and Thief's and Dancer's ranks,
    /// at the table's levels and values (75 holds).
    #[test]
    fn dual_wield_continues_above_seventy_five() {
        let at = |job, l| reduction(crate::post75_traits::career_at(job, l));
        let nin = |l| at(Job::Ninja, l);
        assert_eq!([nin(75), nin(84), nin(85)], [30, 30, 35]);
        let thf = |l| at(Job::Thief, l);
        assert_eq!(
            [thf(75), thf(82), thf(83), thf(90), thf(98)],
            [0, 0, 10, 15, 25]
        );
        let dnc = |l| at(Job::Dancer, l);
        assert_eq!([dnc(79), dnc(80)], [0, 30]);
        assert_eq!(at(Job::Warrior, 99), 0);
        let thief = crate::post75_traits::career_at(Job::Thief, 83);
        assert!(sub_allowed(thief, Item::BronzeKnife));
    }
    #[test]
    fn dual_wield_ranks_and_structural_offhand_weapons() {
        assert_eq!(level_reduction(9), 0);
        assert_eq!(level_reduction(10), 10);
        assert_eq!(level_reduction(44), 15);
        assert_eq!(level_reduction(65), 30);
        assert!(offhand_weapon(Item::BronzeKnife));
        assert!(offhand_weapon(Item::OnionDagger));
        assert!(!offhand_weapon(Item::Cesti));
        assert!(!offhand_weapon(Item::AshStaff));
        assert!(!offhand_weapon(Item::LauanShield));
        // Ordinary careers have no trait.
        let warrior = Career::start_equipped(Job::Warrior).unwrap();
        assert_eq!(reduction(warrior), 0);
        assert!(!sub_allowed(warrior, Item::BronzeKnife));
    }
}
