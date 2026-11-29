//! Explicit136 validation; the frozen135 source-only validator remains unchanged.
//! Valid domain records do not enable the gated instance/combat runtime.
use crate::{
    jobs::Job,
    pets::{Field as Pets, Kind, Owner},
    practice::Outcome,
    puppetmaster_trial::{acquisition::Stage, progress::Phase as TrialPhase},
    puppetmaster_trial_effects::Field as Effects,
    puppetmaster_trial_instance::Field as Instance,
    puppetmaster_trial_witness::{Context, Field as Witness, Phase},
};

pub fn validate(
    c: Context<'_>,
    witness: Witness,
    instance: Instance,
    effects: Effects,
    pets: Pets,
) -> Result<(), String> {
    validate_inner(c, witness, instance, effects, pets, false)
}
pub fn validate_runtime(
    c: Context<'_>,
    witness: Witness,
    instance: Instance,
    effects: Effects,
    pets: Pets,
) -> Result<(), String> {
    validate_inner(c, witness, instance, effects, pets, true)
}
fn validate_inner(
    c: Context<'_>,
    witness: Witness,
    instance: Instance,
    effects: Effects,
    pets: Pets,
    runtime_terminal: bool,
) -> Result<(), String> {
    instance.validate()?;
    effects.validate()?;
    if !instance.adopted() {
        if effects.used() {
            return Err("PUP trial effects require explicit instance policy".into());
        }
        return witness.validate_context(c);
    }
    witness.validate()?;
    c.trial.validate()?;
    c.toolkit.validate()?;
    c.rewards.validate()?;
    if !witness.adopted()
        || !c.source_available
        || !c.toolkit.adopted()
        || !c.rewards.three_artifact_quests_complete()
        || !crate::campaign::nation_play(c.career.campaign())
        || !matches!(
            crate::job_content::rules_for(c.career)?.level_cap(),
            70..=99
        )
        || instance.active() != c.trial.progress.inside()
    {
        return Err("PUP instance extension prerequisites or inside context differ".into());
    }
    if let Some(binding) = instance.binding() {
        if c.trial.progress.attempt() != Some(binding.attempt)
            || c.scene != binding.attempt.scene
            || c.population != binding.attempt.population
            || c.career.main() != Some(Job::Puppetmaster)
            || !c.career.solo_trial()
            || c.circuit_active
            || witness.phase() != Phase::Witnessed
            || c.trial.proof.stage() != Stage::Spent
        {
            return Err("PUP active instance lacks its exact paid attempt/source receipt".into());
        }
        match c.trial.boss.valkeng_generation() {
            None if !effects.used() && !pets.hostile().present() => {}
            Some(generation)
                if effects.attempt() == Some(binding.attempt)
                    && effects.valkeng_generation() == Some(generation) =>
            {
                let pet = pets.hostile();
                let live = !c.trial.boss.valkeng_defeated()
                    && pet.kind() == Some(Kind::Automaton)
                    && pet.owner() == Some(Owner::Hostile(binding.attempt.owner))
                    && pet.generation() == generation
                    && pet.alive()
                    && pet.placed()
                    && pet.scene() == c.scene
                    && pet.population() == c.population;
                let defeated = c.trial.boss.valkeng_defeated()
                    && !pet.alive()
                    && pet.generation() == generation
                    && effects.spikes(generation).is_none();
                let retired_terminal = runtime_terminal
                    && !c.trial.progress.running()
                    && !pet.present()
                    && pet.generation() == generation;
                if !live && !defeated && !retired_terminal {
                    return Err("PUP effects differ from actual live/defeated Valkeng".into());
                }
                if c.trial.progress.running() {
                    c.feedback.validate()?;
                    let key = effects
                        .player_key()
                        .ok_or("PUP effects lack player lifetime")?;
                    if !c.feedback.adopted()
                        || c.feedback.find(key).is_none()
                        || c.feedback.scene != c.scene
                        || c.feedback.population != c.population
                    {
                        return Err("PUP effects differ from the actual player lifetime".into());
                    }
                }
            }
            _ => return Err("PUP trial effects/Valkeng lifetime disagree".into()),
        }
        if !c.trial.progress.running() {
            let mut cleared = effects;
            cleared.clear_effects();
            if cleared != effects {
                return Err(
                    "Terminal PUP instance retained active elemental/spikes effects".into(),
                );
            }
        }
    } else if effects.used() || c.trial.progress.inside() {
        return Err("PUP local effects or inside state survived instance exit".into());
    }
    // The source record's canonical lineage remains valid after spending or
    // returning; the new envelope authenticates the additional progress phases.
    match (witness.phase(), c.trial.proof.stage()) {
        (Phase::Idle, Stage::Idle)
            if witness.next_serial() == 1
                && witness.last_resolved() == 0
                && witness.accepted_cycle() == 0
                && witness.last_resolved_cycle() == 0 => {}
        (Phase::Idle, Stage::Accepted)
            if witness.accepted_cycle() == c.trial.proof.cycle()
                && witness.accepted_cycle() > witness.last_resolved_cycle()
                && !c.trial.progress.inside() => {}
        (Phase::Captured, Stage::Accepted) => {
            let o = witness
                .origin()
                .ok_or("PUP captured source origin missing")?;
            let r = c.source_round.ok_or("PUP captured source round missing")?;
            c.feedback.validate()?;
            if c.trial.progress.inside()
                || c.health.hp == 0
                || c.career.main() != Some(Job::Puppetmaster)
                || !(66..=99).contains(&crate::melee_skills::career_level(c.career))
                || c.circuit_active
                || c.scene != o.scene
                || c.population != o.population
                || o.cycle != c.trial.proof.cycle()
                || o.capture_tick > c.tick
                || r.opponent.npc_id() != o.actor
                || !r.active()
                || r.outcome != Outcome::Active
                || r.enemy_hp == 0
                || r.enemy_hp > o.max_hp
                || r.max_hp() != o.max_hp
                || r.enemy_reference() != Some(o.reference)
                || !c.feedback.adopted()
                || c.feedback.scene != o.scene
                || c.feedback.population != o.population
                || c.feedback.find(o.key()).is_none()
            {
                return Err("Extended PUP source capture differs from actual encounter".into());
            }
        }
        (Phase::Witnessed, Stage::Ready | Stage::Issued | Stage::Spent) => {
            let o = witness
                .origin()
                .ok_or("PUP witnessed source origin missing")?;
            if o.cycle != c.trial.proof.cycle()
                || o.resolution_tick > c.tick
                || (c.trial.proof.stage() == Stage::Spent && c.trial.progress.attempts() == 0)
            {
                return Err("Extended PUP proof lineage/clock differs".into());
            }
        }
        _ => return Err("Extended PUP proof lacks its exact source witness".into()),
    }
    if !instance.active()
        && matches!(
            c.trial.progress.phase(),
            TrialPhase::Preparing | TrialPhase::Engaged
        )
    {
        return Err("Running PUP trial lacks its durable instance slot".into());
    }
    Ok(())
}

/// Project only the solo flag for a staged paid instance entry or checked exit.
/// The host must authenticate the transition/cost/return and commit all records
/// atomically. This primitive does not admit runtime combat or grant a cap.
pub fn project_career(
    mut career: crate::jobs::Career,
    trial: crate::puppetmaster_trial::Field,
    instance: Instance,
) -> Result<crate::jobs::Career, String> {
    trial.validate()?;
    instance.validate()?;
    if !instance.adopted()
        || !trial.used()
        || trial.progress.attempts() == 0
        || trial.progress.inside() != instance.active()
        || !crate::campaign::nation_play(career.campaign())
        || career.main() != Some(Job::Puppetmaster)
        || !(66..=99).contains(&crate::melee_skills::career_level(career))
        || !matches!(crate::job_content::rules_for(career)?.level_cap(), 70..=99)
    {
        return Err("PUP solo projection requires a paid eligible instance attempt".into());
    }
    if let Some(binding) = instance.binding() {
        if trial.progress.attempt() != Some(binding.attempt) {
            return Err("PUP solo projection attempt differs".into());
        }
    } else if !matches!(trial.progress.phase(), TrialPhase::Won | TrialPhase::Lost) {
        return Err("PUP solo exit projection requires a terminal outcome".into());
    }
    career.set_solo_trial(instance.active())?;
    Ok(career)
}
