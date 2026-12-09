//! The player's movement this tick: the rules the collision step runs by
//! and the stride the statuses give. One rule for the host's step and for
//! whoever presents it (the follow camera keeps pace with it).
use super::State;
use crate::collision::Rules;

impl State {
    /// The movement rules and stride of the player's next step.
    ///
    /// re754: the session movement rate scales the original's speed (walk
    /// and run together). A chocobo rider runs at the mount speed
    /// (`crate::chocobo`), which the session rate scales too and the
    /// walker's modifiers do not touch (LandSandBoat's mount speed).
    pub fn player_step(&self) -> (Rules, f32) {
        let mut rules = self.session_rules.player_movement();
        let riding = self.ride.is_some();
        if riding {
            rules.speed *= crate::chocobo::speed_scale();
        }
        let mut stride = if self.limit_break.crests.cursed() {
            0.5
        } else {
            1.
        };
        if self.party_battle.traits_extra.slowed(0) {
            stride *= 0.5;
        }
        if self.thf.fleeing() {
            stride *= crate::thf_toolkit::FLEE_STRIDE;
        }
        // Gated Dancer Chocobo Jig.
        if self.dancer_state.jig_active() {
            stride *= crate::dancer::JIG_STRIDE;
        }
        // Gated Bolter's Roll: its strength in percent.
        stride *= 1.
            + f32::from(
                self.corsair_roll
                    .strength(crate::corsair_rolls::Effect::MovementSpeed),
            ) / 100.;
        (rules, if riding { 1. } else { stride })
    }
    /// The player's run speed over the original's (5 units a second): the
    /// Gameplay movement rate, a mount, Flee, Chocobo Jig, Bolter's Roll,
    /// and the slowing statuses.
    pub fn player_pace(&self) -> f32 {
        let (rules, stride) = self.player_step();
        rules.speed * stride / crate::collision::RUN_SPEED
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;

    /// The pace is the step's own speed over the original's run: 1 by
    /// default, the Gameplay movement rate when that is raised or lowered.
    #[test]
    fn the_pace_is_the_steps_speed_over_the_original_run() {
        let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
        let (rules, stride) = h.state.player_step();
        assert_eq!(rules, crate::collision::Rules::ORIGINAL);
        assert_eq!(stride.to_bits(), 1f32.to_bits());
        assert_eq!(h.state.player_pace(), 1.);
        for (percent, pace) in [(200u16, 2.), (150, 1.5), (50, 0.5)] {
            h.state.session_rules =
                crate::session_rules::Rules::new(100, 100, 100, 100, percent, 100, 100);
            assert_eq!(h.state.player_pace(), pace, "{percent}");
            assert_eq!(
                h.state.player_step().0,
                h.state.session_rules.player_movement()
            );
        }
    }
}
