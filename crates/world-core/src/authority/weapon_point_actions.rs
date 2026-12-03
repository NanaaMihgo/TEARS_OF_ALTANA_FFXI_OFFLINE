//! The Vigil weapons' weapon skill points in play (`crate::weapon_points`)
//! and the mythic weapon skills they open: a landed weapon skill credits
//! the weapon that made it; Unlocking a Myth (`content/lsb/quest-chains.tsv`,
//! `crate::quest_log`) teaches the job's mythic weapon skill.
use super::State;
use crate::{inventory::Item, loadout::Slot, weapon_skills::Id};

/// The main job level from which a learned mythic weapon skill can be used
/// (LandSandBoat's `CanUseWeaponskill`: a weapon skill of skill level 0,
/// learned, at main level 75).
pub(super) const LEARNED_LEVEL: u8 = 75;

impl State {
    /// Whether mythic weapon skill `id` is open to the character: learned in
    /// its job's Unlocking a Myth (the quest completed) for the main job at
    /// level 75 or more, or its Vigil weapon worn with all its points (the
    /// weapon's ADDS_WEAPONSKILL; LandSandBoat's `BuildingCharWeaponSkills`).
    /// The weapon skill's other rules (job, weapon family, skill) still
    /// apply. `false` for a row that is not mythic.
    pub fn mythic_open(&self, id: Id) -> bool {
        let Some(row) = crate::weapon_points::for_ws(id.id()) else {
            return false;
        };
        let learned = self
            .career
            .main()
            .is_some_and(|j| self.quest_log.mythic_learned(row.ws, j as u8))
            && crate::melee_skills::career_level(self.career) >= LEARNED_LEVEL;
        let worn = [Slot::Main, Slot::Range]
            .into_iter()
            .any(|s| self.inventory.equipped(s) == Some(row.item))
            && self.weapon_points.unlocked(row.item);
        learned || worn
    }
}

/// A weapon skill landed on the monster of `round` (its first hit not
/// missed): the weapon that made it (`ranged`: the ranged slot's, else the
/// main hand's) gains `crate::weapon_points::earned(chain_level)` points,
/// up to its count, unless the monster checks "Too weak" (ENGINE: the
/// engine's own check, `crate::aggro::too_weak`). A weapon that gathers no
/// points is left alone. Returns the points added.
pub(super) fn credit(
    state: &mut State,
    round: crate::practice::Round,
    ranged: bool,
    chain_level: u8,
) -> u16 {
    let slot = if ranged { Slot::Range } else { Slot::Main };
    let Some(item) = state.inventory.equipped(slot) else {
        return 0;
    };
    if crate::weapon_points::row(item).is_none()
        || crate::aggro::too_weak(
            crate::melee_skills::foe_level(round),
            crate::melee_skills::career_level(state.career),
        )
    {
        return 0;
    }
    let added = state
        .weapon_points
        .credit(item, crate::weapon_points::earned(chain_level));
    if added > 0 && state.weapon_points.unlocked(item) {
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(
                "Your Vigil weapon holds all its weapon skill points.",
            ),
        );
    }
    added
}

/// `item` left the character (thrown away): a Vigil weapon no longer held
/// loses its points with it.
pub(super) fn discarded(state: &mut State, item: Item) {
    if state.inventory.count(item) == 0 {
        state.weapon_points.clear(item);
    }
}
