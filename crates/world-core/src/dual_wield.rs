//! Dual Wield trait (`docs/NINJA_CENSUS.md` consumer 5). A qualifying career
//! may hold a one-handed melee weapon in Sub. The shared melee round then
//! swings both hands (the existing paired strike at ticks 15 and 21), and
//! the cycle is the summed delay reduced by the trait.
//!
//! The ranks are the job traits' ([`crate::trait_book`]), the stronger of the
//! main and the support job. The offhand strike reuses the round's main-hand
//! damage.
use crate::{
    inventory::{Bag, Item},
    jobs::Career,
    loadout::Slot,
};

/// The pair range the round's structural cycle validators already admit.
pub const MIN_CYCLE: u16 = 300;
pub const MAX_CYCLE: u16 =
    crate::campaign_timing::BASE_HAND_TO_HAND_DELAY + crate::campaign_timing::CESTI_DELAY;

/// Delay reduction percent; 0 without the trait.
pub fn reduction(career: Career) -> u16 {
    crate::trait_book::value(career, crate::trait_book::id::DUAL_WIELD)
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
    use crate::jobs::Job;
    /// Levels 76-99: Ninja's fifth rank, and Thief's and Dancer's ranks,
    /// at the table's levels and values (75 holds).
    #[test]
    fn dual_wield_continues_above_seventy_five() {
        let at = |job, l| reduction(crate::trait_book::career_at(job, l));
        let nin = |l| at(Job::Ninja, l);
        assert_eq!([nin(75), nin(84), nin(85)], [30, 30, 35]);
        let thf = |l| at(Job::Thief, l);
        assert_eq!(
            [thf(75), thf(82), thf(83), thf(90), thf(98)],
            [0, 0, 10, 15, 25]
        );
        let dnc = |l| at(Job::Dancer, l);
        assert_eq!([dnc(19), dnc(20), dnc(79), dnc(80)], [0, 10, 25, 30]);
        assert_eq!(at(Job::Warrior, 99), 0);
        let thief = crate::trait_book::career_at(Job::Thief, 83);
        assert!(sub_allowed(thief, Item::BronzeKnife));
    }
    #[test]
    fn dual_wield_ranks_and_structural_offhand_weapons() {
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
