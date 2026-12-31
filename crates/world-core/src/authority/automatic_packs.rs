//! Every rules pack a character has earned takes effect by itself.
//!
//! The packs (attributes, melee, weapon families, job traits, job abilities,
//! the Bard and Puppetmaster rules, ...) were once started one by one with
//! `Command::Adopt*` at the home job station. In the game itself job traits
//! are passive and job abilities simply appear, so real play turns
//! [`Authority::with_automatic_packs`] on: each frame, every pack whose own
//! requirements hold (content present, packs before it, the job, an earned
//! automaton) starts, wherever the character stands. The packs' other
//! conditions still hold: nothing starts in a fight, in mid-cast, in a solo
//! trial or while downed; it starts as soon as that is over.
//!
//! Nothing with a price is given here: merit points, scrolls, quests and
//! commissions keep their own steps. The commands stay for saves, tests and
//! older clients.
use super::*;

impl Authority {
    /// Trusted session configuration, off by default: start every earned
    /// rules pack without a visit or a command.
    pub fn with_automatic_packs(mut self, on: bool) -> Self {
        self.automatic_packs = on;
        self
    }

    /// Start what can start now, in the order the packs need each other. A
    /// pack that refuses is no reason to stop the frame: it waits.
    pub(super) fn adopt_ready_packs(&mut self) {
        if !self.automatic_packs
            || self.state.paused
            || self.state.health.hp == 0
            || self.state.career.main().is_none()
            || !crate::campaign::nation_play(self.state.career.campaign())
        {
            return;
        }
        self.state.packs_anywhere = true;
        let done = self.adopt_in_order();
        self.state.packs_anywhere = false;
        debug_assert!(done.is_ok(), "{done:?}");
    }

    fn adopt_in_order(&mut self) -> Result<(), String> {
        use crate::jobs::Job;
        let (main, support) = {
            let c = self.state.career;
            (c.main(), c.support().selected())
        };
        let has = |jobs: &[Job]| {
            main.is_some_and(|j| jobs.contains(&j)) || support.is_some_and(|j| jobs.contains(&j))
        };
        let state = self.state.as_mut();
        let career = state.career;
        // What everything else fights with.
        if state.attribute_adoption_blocker().is_none() {
            let bag = state.inventory;
            state.party_battle.attributes.adopt(career, bag, true)?;
        }
        if state.physical_adoption_blocker().is_none() {
            let attributes = state.party_battle.attributes;
            let (skills, afflictions) = (state.tactical.skills, state.afflictions.enabled());
            state
                .party_battle
                .physical
                .adopt(career, attributes, skills, afflictions)?;
        }
        if state.combat_family_adoption_blocker().is_none() {
            state.tactical.skills.adopt_extension(career, true)?;
        }
        if state.blade_adoption_blocker().is_none() {
            state.tactical.skills.adopt_blades(career, true)?;
        }
        if state.defense_adoption_blocker().is_none() {
            state.tactical.skills.adopt_defense(career, true)?;
        }
        if state.ranged_adoption_blocker().is_none() {
            state.tactical.skills.adopt_ranged(career, true)?;
        }
        if state.weapon_skill_adoption_blocker().is_none() {
            let (physical, skills) = (state.party_battle.physical, state.tactical.skills);
            state.weapon_skills.adopt(career, physical, skills, true)?;
        }
        if state.merit_weapon_skill_adoption_blocker().is_none() {
            state.merit_weapon_skills.adopt(career, true)?;
        }
        // The jobs' own traits and abilities.
        if state.job_trait_adoption_blocker().is_none() {
            state.party_battle.traits.adopt(career, true)?;
        }
        if state.job_trait_extra_adoption_blocker().is_none() {
            state.party_battle.traits_extra.adopt(career, true)?;
        }
        if state.party_ability_adoption_blocker().is_none() {
            let (physical, abilities) = (state.party_battle.physical, state.tactical.abilities);
            state
                .party_abilities
                .adopt(career, physical, abilities, true)?;
        }
        if state.support_ability_adoption_blocker().is_none() {
            state.support_abilities.adopt(career, true)?;
        }
        if state.thf_adoption_blocker().is_none() {
            state.thf.adopt(career, true)?;
        }
        if state.mnk_toolkit_adoption_blocker().is_none() {
            state.mnk_toolkit.adopt(career, true)?;
        }
        if has(&[Job::Bard]) {
            if state.bard_adoption_blocker().is_none() {
                bard_actions::start_bard(state)?;
            }
            if state.bard_tempo_adoption_blocker().is_none() {
                state.bard_tempo.adopt();
            }
        }
        // The automaton's rules follow the earned starter automaton.
        if state.puppetmaster_rewards.starter_earned() {
            self.adopt_automaton_packs()?;
        }
        Ok(())
    }

    fn adopt_automaton_packs(&mut self) -> Result<(), String> {
        let state = self.state.as_mut();
        if state.puppetmaster_mechanics_blocker().is_none() {
            state.puppetmaster_effects.adopt();
        }
        if state.puppetmaster_triggers_blocker().is_none() {
            state.puppetmaster_triggers.adopt();
        }
        if state.puppetmaster_feedback_blocker().is_none() {
            state.puppetmaster_feedback.adopt();
        }
        if state.puppetmaster_circuits_blocker().is_none() {
            state.puppetmaster_circuits.adopt();
        }
        if state.puppetmaster_damage_blocker().is_none() {
            state.puppetmaster_damage.adopt();
        }
        if state.puppetmaster_toolkit_blocker().is_none() {
            state.puppetmaster_toolkit.adopt();
        }
        if state
            .puppetmaster_trial_source_blocker(crate::puppetmaster_trial_witness::Action::Adopt)
            .is_none()
        {
            let before = state.puppetmaster_witness;
            state.puppetmaster_witness.adopt();
            if puppetmaster_trial_source_actions::validate_source_context(state).is_err() {
                state.puppetmaster_witness = before;
            }
        }
        if state
            .puppetmaster_trial_travel_blocker(
                crate::puppetmaster_trial_travel::Action::AdoptRuntime,
            )
            .is_none()
        {
            let before = (
                state.puppetmaster_instance,
                state.puppetmaster_trial_runtime,
            );
            state.puppetmaster_instance.adopt();
            state.puppetmaster_trial_runtime.adopt();
            if puppetmaster_trial_source_actions::validate_source_context(state).is_err() {
                (
                    state.puppetmaster_instance,
                    state.puppetmaster_trial_runtime,
                ) = before;
            }
        }
        if state.puppetmaster_gear_effects_adoption_blocker().is_none() {
            state.puppetmaster_gear_effects.adopt();
        }
        if state.puppetmaster_auxiliary_adoption_blocker().is_none() {
            state.puppetmaster_auxiliary.adopt();
        }
        if state
            .puppetmaster_stringing_blocker(crate::puppetmaster_stringing::Action::Adopt)
            .is_none()
        {
            state.puppetmaster_stringing.adopt();
        }
        Ok(())
    }
}
