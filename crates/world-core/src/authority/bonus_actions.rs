//! What a meal and the effects of `crate::job_kit` add to the modifiers the
//! worn gear has (`State::gear`).
use super::*;
use crate::gear_mods::Mod;

impl State {
    /// The sum of a modifier from all but the worn gear.
    pub(super) fn other_bonus(&self, m: Mod) -> i32 {
        // The Haste of a belt gives way to the spell's.
        let item = if m == Mod::Haste && self.real_magic.effects.haste_percent(0) > 0 {
            0
        } else {
            self.item_uses.modifier(m)
        };
        // The Grounds' prowesses (`side_systems::valor`).
        let prowess = self.side_run.valor.modifier(m);
        self.meal.modifier(m)
            + item
            + self.merit_bonus(m)
            + self.job_point_bonus(m)
            + self.kit_bonus(m)
            + post75_actions::bonus(self, m)
            + prowess
            + self.trait_bonus(m)
            + self.composure_bonus(m)
    }
    /// Composure's accuracy, by level.
    fn composure_bonus(&self, m: Mod) -> i32 {
        if m == Mod::Accuracy && self.support_abilities.composed() {
            let level = crate::melee_skills::career_level(self.career);
            crate::support_abilities::composure_accuracy(level)
        } else {
            0
        }
    }
}

/// The meal's percent of the player's magic accuracy, up to its cap. The
/// engine's magic accuracy is a shift of the chance to land, so the percent
/// is of the casting skill: LandSandBoat's magic accuracy is skill first of
/// all.
pub(super) fn meal_magic_accuracy(s: &State) -> i16 {
    let Some(meal) = s.meal.effects() else {
        return 0;
    };
    let (percent, cap) = meal.magic_accuracy_percent;
    if percent == 0 {
        return 0;
    }
    let skill = s.magic_skill(crate::magic_skills::Skill::Enfeebling);
    (crate::meals::Effects::percent(skill, (percent, cap)) - skill) as i16
}
