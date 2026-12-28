//! Typed, independent pet consumers. Admission remains the owning job's duty.
use super::*;
use crate::pets::{Command as OrderCommand, Kind, Owner, Recipient, Status, Target};
use crate::puppetmaster_effects::AttackKind;

const MELEE: u16 = crate::pets::SWING;
// A saved typed channel into the real player Round, not an eighth friendly
// actor. The impossible NPC id and spell tag have no legacy wire meaning.
pub(super) const PLAYER_MELEE: u32 = u32::MAX;
pub(super) const PLAYER_MELEE_SPELL: u16 = u16::MAX;

/// Cancel only this exact PET source's paid work. Its owner, target bindings,
/// finite resources, recasts, recovery and already active effects survive.
pub(super) fn cancel_bard_sleep(state: &mut State, recipient: Recipient) -> Result<(), String> {
    let hostile = if state.pets.player().admits(recipient) {
        false
    } else if state.pets.hostile().admits(recipient) {
        true
    } else {
        return Err("Sleeping PET source no longer has its exact generation".into());
    };
    puppetmaster_actions::pet_mut(state, hostile).cancel_action();
    puppetmaster_actions::runtime_mut(state, hostile).pending = None;
    let (effects, triggers, feedback, circuits, toolkit) = if hostile {
        (
            &mut state.puppetmaster_effects.hostile,
            &mut state.puppetmaster_triggers.hostile,
            &mut state.puppetmaster_feedback.hostile,
            &mut state.puppetmaster_circuits.hostile,
            &mut state.puppetmaster_toolkit.hostile,
        )
    } else {
        (
            &mut state.puppetmaster_effects.player,
            &mut state.puppetmaster_triggers.player,
            &mut state.puppetmaster_feedback.player,
            &mut state.puppetmaster_circuits.player,
            &mut state.puppetmaster_toolkit.player,
        )
    };
    effects.pending = None;
    effects.augment = None;
    triggers.wind = None;
    triggers.spikes = None;
    feedback.pending = None;
    feedback.channel = None;
    circuits.pending = None;
    toolkit.pending = None;
    if hostile {
        state.maat.clear_summoner_pact();
        state.puppetmaster_trial.boss.cancel_pet();
    } else {
        state.beastmaster.clear_payment();
        state.dragoon.clear_payment();
        state.summoner.clear_payment();
    }
    Ok(())
}

/// Keep frozen native Sleep potency/timing intact while coordinating its
/// directional priority with a separately owned Lullaby.
pub(super) fn apply_sleep(
    state: &mut State,
    recipient: Recipient,
    spell: crate::spellbook::Spell,
    ticks: u16,
    potency: u16,
) -> bool {
    let target = Target::Friendly(recipient);
    if super::bard_sleep_actions::sleep_blocked(state, target, spell) {
        return false;
    }
    let applied = if state.pets.player().admits(recipient) {
        state
            .pets
            .player_mut()
            .apply_status(Status::Sleep, ticks, potency)
    } else if state.pets.hostile().admits(recipient) {
        state
            .pets
            .hostile_mut()
            .apply_status(Status::Sleep, ticks, potency)
    } else {
        false
    };
    super::bard_sleep_actions::sleep_landed(state, target, spell, applied);
    applied
}

impl State {
    pub fn pet_order_blocker(&self, order: OrderCommand) -> Option<&'static str> {
        if self.paused || self.conversation.is_open() || self.health.hp == 0 {
            return Some("Cannot order a pet now");
        }
        let pet = self.pets.player();
        if !pet.alive() {
            return Some("No living player pet");
        }
        if pet
            .profile_reference()
            .is_some_and(|r| (38..=61).contains(&r.id))
        {
            return match order {
                OrderCommand::Attack => {
                    self.puppetmaster_ability_blocker(crate::puppetmaster::Ability::Deploy)
                }
                OrderCommand::Follow => {
                    self.puppetmaster_ability_blocker(crate::puppetmaster::Ability::Retrieve)
                }
                OrderCommand::Dismiss => {
                    self.puppetmaster_ability_blocker(crate::puppetmaster::Ability::Deactivate)
                }
                OrderCommand::Stay => Some("Use Puppetmaster Retrieve to withdraw the automaton"),
            };
        }
        if pet.kind() == Some(Kind::Wyvern) && order == OrderCommand::Dismiss {
            return self.dragoon_ability_blocker(crate::dragoon::Ability::Dismiss);
        }
        if self.beastmaster.pet_generation() == Some(pet.generation())
            && matches!(pet.kind(), Some(Kind::Jug | Kind::Charmed))
        {
            if let Some(reason) = self.beastmaster.order_blocker(self.career, order, pet) {
                return Some(reason);
            }
        }
        if order == OrderCommand::Attack {
            if !pet.placed() {
                return Some("Wait for safe pet placement");
            }
            if super::bard_sleep_actions::pet_blocked(self, pet) {
                return Some("Pet cannot act");
            }
            if let Some((owner, generation)) = self.selected_hostile_pet {
                return self.hostile_pet_selection_blocker(owner, generation);
            }
            let Some(target) = self.selected_target else {
                return Some("Select a hostile target");
            };
            if let Some(reason) = self.encounter_target_blocker(target) {
                return Some(reason);
            }
        }
        None
    }
    pub fn hostile_pet_selection_blocker(
        &self,
        owner: u32,
        generation: u32,
    ) -> Option<&'static str> {
        let pet = self.pets.hostile();
        if !pet.alive()
            || !pet.placed()
            || pet.owner() != Some(Owner::Hostile(owner))
            || pet.generation() != generation
            || !owner_alive(self, owner)
        {
            return Some("Hostile pet is no longer available");
        }
        if !reaches(self, self.player.position, pet.position(), 20.) {
            return Some("Hostile pet beyond 20m or obscured");
        }
        None
    }
    pub fn hostile_pet_attack_blocker(&self) -> Option<&'static str> {
        let (owner, generation) = self.selected_hostile_pet?;
        if let Some(reason) = self.hostile_pet_selection_blocker(owner, generation) {
            return Some(reason);
        }
        if self.health.hp == 0
            || self.paused
            || self.player_asleep()
            || self.conversation.is_open()
            || self.real_magic.cast().is_some()
            || self.magic.casting.is_some()
        {
            return Some("Cannot strike now");
        }
        if self
            .practice
            .is_none_or(|r| !r.active() || r.cooldown > 0 || r.player_swing.is_some())
        {
            return Some("Melee recovering");
        }
        if !reaches(
            self,
            self.player.position,
            self.pets.hostile().position(),
            2.5,
        ) {
            return Some("Hostile pet beyond melee reach");
        }
        if !self.may_swing_at(Some(self.pets.hostile().position())) {
            return Some(NOT_FACING);
        }
        None
    }
}
impl Authority {
    pub(super) fn pet_order(&mut self, command: OrderCommand) -> Result<bool, String> {
        if self
            .state
            .pets
            .player()
            .profile_reference()
            .is_some_and(|r| (38..=61).contains(&r.id))
        {
            return match command {
                OrderCommand::Attack => {
                    self.use_puppetmaster_ability(crate::puppetmaster::Ability::Deploy)
                }
                OrderCommand::Follow => {
                    self.use_puppetmaster_ability(crate::puppetmaster::Ability::Retrieve)
                }
                OrderCommand::Dismiss => {
                    self.use_puppetmaster_ability(crate::puppetmaster::Ability::Deactivate)
                }
                OrderCommand::Stay => Ok(false),
            };
        }
        if self.state.pet_order_blocker(command).is_some() {
            return Ok(false);
        }
        let mut next = self.state.clone();
        let pet = next.pets.player();
        let drg_canceled = matches!(command, OrderCommand::Follow | OrderCommand::Stay)
            && next.dragoon.payment().is_some();
        if drg_canceled {
            next.dragoon.clear_payment();
        }
        let bst = next.beastmaster.pet_generation() == Some(pet.generation())
            && matches!(pet.kind(), Some(Kind::Jug | Kind::Charmed));
        let charged = bst && next.beastmaster.begin_order(next.career, command, pet);
        if bst && !charged {
            return Ok(false);
        }
        let changed = match command {
            OrderCommand::Dismiss if pet.kind() == Some(Kind::Wyvern) => {
                dragoon_actions::dismiss(&mut next)?
            }
            OrderCommand::Dismiss => release_player(&mut next)?,
            OrderCommand::Follow => {
                let canceled = next.pets.player_mut().cancel_action();
                next.pets.player_mut().set_order(crate::pets::Order::Follow) || canceled
            }
            OrderCommand::Stay => {
                let canceled = next.pets.player_mut().cancel_action();
                next.pets.player_mut().set_order(crate::pets::Order::Stay) || canceled
            }
            OrderCommand::Attack => {
                let target = next.selected_hostile_pet.map_or_else(
                    || Target::Enemy(next.selected_target.expect("validated target")),
                    |(owner, generation)| {
                        Target::Friendly(Recipient::HostilePet { owner, generation })
                    },
                );
                if let Target::Enemy(enemy) = target {
                    claim_enemy(&mut next, enemy, false)?;
                }
                let pet = next.pets.player_mut();
                let changed = pet.set_target(Some(target));
                pet.set_order(crate::pets::Order::Attack) || changed
            }
        };
        if changed || charged || drg_canceled {
            beastmaster_actions::reconcile(&mut next);
            next.battle
                .push(next.clock.ticks(), crate::battle::Kind::PetOrder(command));
            self.state = next;
        }
        Ok(changed || charged || drg_canceled)
    }
    pub(super) fn strike_hostile_pet(&mut self) -> Result<bool, String> {
        if self.state.selected_hostile_pet.is_none()
            || self.state.action_blocker(Action::Strike).is_some()
        {
            return Ok(false);
        }
        bard_tempo_actions::begin_melee(&mut self.state)
    }
    /// Derive an outgoing candidate without modifying the live authority. The
    /// host publishes it only with its already prepared travel transaction.
    pub fn pet_departure_checkpoint(&self) -> Result<Checkpoint, String> {
        self.departing(|a| a.pet_departure_checkpoint_inner())
    }
    fn pet_departure_checkpoint_inner(&self) -> Result<Checkpoint, String> {
        if self.state.puppetmaster_instance.active() {
            return Err(
                "Use the checked Puppetmaster instance return before ordinary pet departure".into(),
            );
        }
        let mut next = self.checkpoint();
        if let Some(origin) = next.puppetmaster_witness.origin() {
            next.puppetmaster_witness
                .cancel_capture(origin.serial, origin.epoch);
        }
        // All admitted pet actions are scene-owned. Cancel on the outgoing
        // candidate only; paid TP/MP, charges and recovery remain consumed.
        next.pets.player_mut().cancel_action();
        next.pets.player_mut().set_target(None);
        next.pets.player_mut().set_order(crate::pets::Order::Follow);
        next.beastmaster.clear_payment();
        next.dragoon.arrive();
        next.summoner.arrive();
        next.summoner_wards.arrive();
        next.puppetmaster.arrive();
        next.puppetmaster_gear_effects.arrive();
        // This candidate still belongs to the source scene. Only arrival may
        // unbind it; retain finite pools and paid clocks through failed travel.
        next.puppetmaster_effects.player.pending = None;
        next.puppetmaster_effects.player.augment = None;
        next.puppetmaster_effects.hostile = Default::default();
        next.puppetmaster_triggers.player.wind = None;
        next.puppetmaster_triggers.player.spikes = None;
        next.puppetmaster_triggers.hostile = Default::default();
        next.puppetmaster_feedback.cells = [Default::default(); 32];
        next.puppetmaster_feedback.player.attack_key = None;
        next.puppetmaster_feedback.player.defense_key = None;
        next.puppetmaster_feedback.player.attack_observed = 0;
        next.puppetmaster_feedback.player.defense_observed = 0;
        next.puppetmaster_feedback.player.attack_feedback = [0; 4];
        next.puppetmaster_feedback.player.defense_feedback = [0; 4];
        next.puppetmaster_feedback.player.pending = None;
        next.puppetmaster_feedback.player.channel = None;
        next.puppetmaster_feedback.hostile = Default::default();
        next.puppetmaster_circuits.player.pending = None;
        next.puppetmaster_circuits.hostile = Default::default();
        next.puppetmaster_circuits.cells = [Default::default(); 32];
        next.puppetmaster_toolkit.player.pending = None;
        next.puppetmaster_toolkit.hostile = Default::default();
        next.puppetmaster_damage.player.steam = None;
        next.puppetmaster_damage.hostile = Default::default();
        let caps = checkpoint_resource_caps(&next);
        next.health.hp = next.health.hp.min(caps.hp);
        next.magic.mana = next.magic.mana.min(caps.mp);
        if let Some(mut round) = next.practice {
            round.sync_character(next.career, next.health.hp)?;
            {
                let d = next.data_mut();
                d.battle_group
                    .synchronize(&mut round, d.career, d.health.hp)?;
            }
            next.practice = Some(round);
        }
        {
            let d = next.data_mut();
            d.ambient.synchronize(d.practice, d.career, d.health.hp)?;
        }
        // Every recipient binding refers to this outgoing scene. Cancel its
        // real channel on the candidate; no failed travel mutates live state.
        let casters: Vec<_> = next.pets.cast_bindings().map(|b| b.caster).collect();
        for caster in casters {
            cancel_checkpoint_cast(&mut next, caster);
        }
        if let Some(lease) = next
            .pets
            .player()
            .lease()
            .filter(|l| l.kind == Kind::Charmed)
        {
            release_source(&mut next, self.state.area.as_deref(), lease)?;
            next.pets.player_mut().release();
            next.beastmaster.clear_pet();
        }
        if let Some(lease) = next.pets.hostile().lease() {
            release_source(&mut next, self.state.area.as_deref(), lease)?;
            if next
                .pets
                .player()
                .pending()
                .is_some_and(|p| matches!(p.target, Target::Friendly(Recipient::HostilePet { .. })))
            {
                next.pets.player_mut().cancel_action();
                next.beastmaster.clear_payment();
            }
            next.maat.defeat_beastmaster_pet(lease.generation);
            next.maat.defeat_dragoon_pet(lease.generation);
            next.maat.defeat_summoner_pet(lease.generation);
            next.pets.hostile_mut().retire();
            next.pets.player_mut().retain_recipients(&[]);
        }
        {
            let d = next.data_mut();
            d.pet_effects.reconcile(d.pets);
        }
        pet_offense::reconcile_checkpoint_transfers(&mut next);
        let keys: Vec<_> = next
            .bard_effects
            .expanded(&next.mixed.bard)
            .keys()
            .filter(|k| matches!(k.target, Target::Friendly(Recipient::HostilePet { .. })))
            .collect();
        for key in keys {
            next.bard_effects.retire(key);
        }
        if next
            .bard_runtime
            .pending(crate::bard_music::Source::Player)
            .is_some_and(|p| {
                matches!(p.aim,crate::bard_music::Aim::Hostile(k) if matches!(k.target,
                Target::Friendly(Recipient::HostilePet { .. })))
            })
        {
            next.bard_runtime.depart_player();
        }
        Ok(next)
    }
}

/// Apply an already mitigated, real typed hit exactly once before finite PET pools.
pub(super) fn apply_pet_damage(
    state: &mut State,
    pet: crate::pets::State,
    incoming: crate::puppetmaster_effects::Incoming,
) -> Result<u16, String> {
    Ok(apply_pet_damage_outcome(state, pet, incoming)?.actual)
}
pub(super) fn apply_pet_damage_outcome(
    state: &mut State,
    pet: crate::pets::State,
    incoming: crate::puppetmaster_effects::Incoming,
) -> Result<crate::puppetmaster_feedback::DamageOutcome, String> {
    apply_pet_damage_outcome_v2(
        state,
        pet,
        crate::puppetmaster_damage::IncomingV2 {
            base: incoming,
            flavor: crate::puppetmaster_damage::DamageFlavor::Unknown,
            role: crate::puppetmaster_damage::PacketRole::Primary,
        },
    )
}
pub(super) fn apply_pet_damage_v2(
    state: &mut State,
    pet: crate::pets::State,
    typed: crate::puppetmaster_damage::IncomingV2,
) -> Result<u16, String> {
    Ok(apply_pet_damage_outcome_v2(state, pet, typed)?.actual)
}
pub(super) fn apply_pet_damage_outcome_v2(
    state: &mut State,
    pet: crate::pets::State,
    typed: crate::puppetmaster_damage::IncomingV2,
) -> Result<crate::puppetmaster_feedback::DamageOutcome, String> {
    let incoming = typed.base;
    use crate::puppetmaster_effects::{AttackKind, DamageKind};
    use crate::puppetmaster_feedback::{DamageOutcome, HitOutcome};
    let Some(recipient) = pet.recipient() else {
        return Ok(DamageOutcome::default());
    };
    if !state.pets.recipient(recipient) {
        return Ok(DamageOutcome::default());
    }
    let prepared = puppetmaster_effects_actions::prepare_hit_v2(state, pet, typed);
    let actual = match pet.owner() {
        Some(Owner::Player) => state.pets.player_mut().receive_damage(prepared.amount),
        Some(Owner::Hostile(_)) => state.pets.hostile_mut().receive_damage(prepared.amount),
        None => 0,
    };
    if incoming.kind != DamageKind::HpCost {
        super::bard_sleep_actions::wake_target(state, Target::Friendly(recipient), actual);
    }
    let outcome = DamageOutcome {
        actual,
        intercepted: prepared.intercepted,
        absorbed: if prepared.intercepted {
            0
        } else {
            prepared.amount.saturating_sub(actual)
        },
    };
    if incoming.kind == DamageKind::Physical
        && !incoming.retaliation
        && matches!(incoming.attack, AttackKind::Melee | AttackKind::Ranged)
    {
        if let Some(source) = incoming.source {
            puppetmaster_feedback_actions::record_hit(
                state,
                source,
                Target::Friendly(recipient),
                if outcome.intercepted {
                    HitOutcome::Defended
                } else if actual > 0 {
                    HitOutcome::Positive
                } else {
                    HitOutcome::Absorbed
                },
            )?;
        }
    }
    puppetmaster_gear_effects_actions::after_damage(state, pet, typed, actual);
    puppetmaster_damage_actions::observe(state, pet, typed, actual);
    puppetmaster_effects_actions::finish_hit(state, prepared, actual)?;
    puppetmaster_trial_runtime_effects::retaliate_spikes(state, recipient, typed, outcome)?;
    Ok(outcome)
}
pub(super) fn scene(state: &State) -> (u64, u64) {
    state
        .area
        .as_ref()
        .map_or((0, 0), |a| (a.binding().scene, a.identity()))
}
fn owner_alive(state: &State, owner: u32) -> bool {
    state
        .round_for_actor(owner)
        .is_some_and(|r| r.active() && r.enemy_hp > 0)
}
pub(super) fn reaches(state: &State, from: Vec3, to: Vec3, range: f32) -> bool {
    from.distance(to) <= range
        && state
            .collision
            .segment_hit(from + Vec3::Y, to + Vec3::Y)
            .is_none()
}
pub(super) fn suppressed(state: &State, actor: u32) -> bool {
    state.pets.player().source_actor() == Some(actor)
        || state.pets.hostile().source_actor() == Some(actor)
}
/// PET hate competes with the actual complete ENV winner. A tie belongs to ENV;
/// scripted Trion mechanics keep their dedicated recipient.
pub(super) fn defender(state: &State, enemy: u32) -> Option<crate::pets::State> {
    let pet = state.pets.player();
    if !pet.alive()
        || !pet.placed()
        || pet
            .recipient()
            .is_some_and(|r| !dragoon_actions::targetable(state, r))
        || state.health.hp == 0
        || state.party_battle.physical.enabled() && state.finale.trion_target(enemy)
        || pet.scene() != scene(state).0
    {
        return None;
    }
    let eligible = crate::enmity::actor_mask(state.career, state.health.hp, state.party_battle);
    let view = state.enmity_view()?;
    let env = view
        .victim(enemy, eligible)
        .and_then(|a| view.entry(enemy, a))
        .map_or(0, |(ce, ve)| u32::from(ce) + u32::from(ve));
    // Complete scores on both sides: ENV and PET hate may each use overflow.
    let score = state.pet_enmity_score(enemy);
    // A tie leaves the monster on the one it is fighting: hits wear a pet's
    // hate down to nothing, and its idle master has none either.
    let fights = pet.order() == crate::pets::Order::Attack
        && pet.target() == Some(crate::pets::Target::Enemy(enemy))
        && state.pet_enmity_entry(enemy).is_some();
    (score > env || score == env && fights).then_some(pet)
}
pub(super) fn defender_position(state: &State, enemy: u32) -> Option<Vec3> {
    defender(state, enemy).map(|p| p.position())
}
pub(super) fn incoming_reach(state: &State, enemy: u32) -> Option<bool> {
    defender_position(state, enemy).map(|p| {
        control_position(state, enemy)
            .is_some_and(|e| reaches(state, e, p, crate::monster_size::melee_reach(enemy)))
    })
}
/// Pet profiles use the shared physical formula with explicit authored Hume/WAR
/// base attributes and B weapon/evasion ranks. Charmed damage is its native row.
pub(super) fn base_fighter(pet: crate::pets::State) -> Result<crate::physical::Fighter, String> {
    use crate::attributes::Attribute as A;
    if !pet.alive() || !(1..=75).contains(&pet.level()) {
        return Err("Pet combat recipient is no longer living and level-bound".into());
    }
    let level = pet.level();
    let stats = crate::attributes::base(
        crate::attributes::Race::Hume,
        crate::jobs::Job::Warrior,
        level,
        None,
    );
    let skill = crate::melee_skills::cap(
        crate::jobs::Job::Warrior,
        level,
        crate::melee_skills::Skill::Axe,
    );
    let damage = if let Some(native) = pet.native() {
        crate::enemies::builtin()?.resolve(native)?.damage
    } else {
        pet.profile()?.damage.saturating_add(u16::from(level) / 2)
    };
    let fighter = crate::physical::Fighter {
        level,
        stats,
        damage,
        rank: damage / 9,
        attack: 8 + skill + stats.get(A::Strength) / 2,
        defense: 8 + u16::from(level) + stats.get(A::Vitality) / 2,
        accuracy: (crate::physical::skill_accuracy(skill) + stats.get(A::Dexterity) / 2)
            / if pet.remaining(Status::Blind) > 0 {
                2
            } else {
                1
            },
        evasion: crate::physical::skill_accuracy(skill) + stats.get(A::Agility) / 2,
        staff: false,
        critical: false,
        critical_bonus: 0,
        critical_evasion: 0,
        critical_damage: 0,
        critical_defense: 0,
        immune: false,
    };
    Ok(fighter)
}
pub(super) fn fighter(pet: crate::pets::State) -> Result<crate::physical::Fighter, String> {
    let mut f = base_fighter(pet)?;
    pet.apply_fighter_modifiers(&mut f);
    Ok(f)
}
pub(super) fn fighter_with_effects(
    state: &State,
    pet: crate::pets::State,
) -> Result<crate::physical::Fighter, String> {
    fighter_without_smoke_accuracy(state, pet).map(|mut f| {
        f.accuracy = puppetmaster_damage_actions::smoke_accuracy(state, pet, f.accuracy);
        f
    })
}
pub(super) fn fighter_without_smoke_accuracy(
    state: &State,
    pet: crate::pets::State,
) -> Result<crate::physical::Fighter, String> {
    beastmaster_actions::pet_fighter(state, pet).map(|mut f| {
        if pet.owner() == Some(Owner::Player)
            && pet.kind() == Some(Kind::Avatar)
            && pet
                .profile_reference()
                .and_then(|p| crate::summoner::Summon::from_profile(p.id))
                .is_some_and(|s| !s.spirit() && !s.terminal())
        {
            f.accuracy = f
                .accuracy
                .saturating_add(crate::summoner::pet_physical_accuracy(
                    state.career,
                    state.summoner_rewards.merits(),
                ));
            f.attack = f
                .attack
                .saturating_add(crate::summoner::pet_physical_attack(
                    state.career,
                    state.summoner_rewards.merits(),
                ));
        }
        if let Some(kind) = pet.kind().filter(|_| pet.owner() == Some(Owner::Player)) {
            state.job_point_pet(kind, &mut f);
        }
        if pet.owner() == Some(Owner::Player) {
            // The pet gifts of the main job at 99 (BST familiar, DRG wyvern,
            // SMN avatar, PUP automaton): physical accuracy and evasion,
            // attack and defence.
            let gift = |m| state.merits.job_points.gift_bonus(m, state.career);
            let acc_eva = gift(crate::job_points::modifier::PET_ACCURACY_EVASION);
            let atk_def = gift(crate::job_points::modifier::PET_ATTACK_DEFENSE);
            f.accuracy = f.accuracy.saturating_add(acc_eva);
            f.evasion = f.evasion.saturating_add(acc_eva);
            f.attack = f.attack.saturating_add(atk_def);
            f.defense = f.defense.saturating_add(atk_def);
        }
        if pet.owner() == Some(Owner::Player)
            && pet.kind() == Some(Kind::Wyvern)
            && state.gear(crate::gear_mods::Mod::WyvernTraits) > 0
        {
            // The support job's traits a fighter's figures can hold.
            if let Some((job, level)) = crate::job_content::rules_for(state.career)
                .ok()
                .and_then(|r| state.career.support_level_for_selected(r).ok().flatten())
            {
                use crate::{job_traits as jt, job_traits_extra as jx};
                let own = |t| match jt::earned_for(t, job, level, None).map(|t| t.effect) {
                    Some(jt::Effect::Percent(n)) => n,
                    _ => 0,
                };
                f.attack = jt::scale_up(f.attack, own(jt::Trait::AttackBonus));
                f.defense = jt::scale_up(f.defense, own(jt::Trait::DefenseBonus));
                let evasion = jx::earned_for(jx::ExtraTrait::EvasionBonus, job, level, None)
                    .map_or(0, |t| match t.effect {
                        jx::Effect::Percent(n) => n,
                        _ => 0,
                    });
                f.evasion = jt::scale_up(f.evasion, evasion);
            }
        }
        let mut f = state.summoner_wards.pet_fighter(pet, f);
        if let Some(r) = pet.recipient() {
            f.accuracy = state.circuits_accuracy(Target::Friendly(r), f.accuracy);
        }
        pet.recipient().map_or(f, |r| {
            state.puppetmaster_toolkit_fighter(Target::Friendly(r), f)
        })
    })
}

pub(super) fn incoming_fighter(
    state: &State,
    enemy: u32,
) -> Option<(crate::physical::Fighter, crate::physical::Fighter)> {
    let pet = defender(state, enemy)?;
    let round = state.round_for_actor(enemy)?;
    Some(puppetmaster_feedback_actions::preview_pair(
        state,
        Target::Enemy(enemy),
        Target::Friendly(pet.recipient()?),
        crate::puppetmaster_effects::AttackKind::Melee,
        crate::physical::enemy(state, round),
        fighter_with_effects(state, pet).ok()?,
    ))
}
pub(super) fn enemy_check(
    state: &mut State,
    round: crate::practice::Round,
    legacy: Option<crate::party::Member>,
    reachable: bool,
    casting: bool,
) -> Result<bool, String> {
    if !dragoon_actions::npc_targetable(state, round.opponent.npc_id()) {
        return Ok(false);
    }
    let Some(pet) = defender(state, round.opponent.npc_id()) else {
        if legacy.is_none()
            && !dragoon_actions::targetable(state, Recipient::Player)
            && !(state.party_battle.physical.enabled()
                && state.finale.trion_target(round.opponent.npc_id()))
        {
            return Ok(false);
        }
        return Ok(crate::melee_skills::enemy_check(
            state, round, legacy, reachable, casting,
        ));
    };
    let paired = crate::melee_skills::enemy_hands(state, round.opponent.npc_id()) == 2
        && round.enemy_swing == Some(20);
    if round.enemy_swing != Some(14) && !paired || !reachable || casting {
        return Ok(true);
    }
    let enemy = round.opponent.npc_id();
    if state.native_asleep(enemy) {
        return Ok(false);
    }
    if state.circuits_slow_pause(enemy) {
        return Ok(true);
    }
    if state
        .mixed
        .control
        .paralyzed(&state.battle_group.controls, enemy)
        && state.tactical.skills.roll(20)
    {
        return Ok(false);
    }
    let intimidation = state
        .beastmaster
        .killer_effect(beastmaster_actions::enemy_family(state, enemy));
    if intimidation > 0 && state.tactical.skills.roll(intimidation) {
        return Ok(false);
    }
    let Ok(recipient) = fighter_with_effects(state, pet) else {
        return Ok(false);
    };
    let source = crate::physical::enemy(state, round);
    let source_target = Target::Enemy(enemy);
    let victim = Target::Friendly(pet.recipient().ok_or("Missing actual PET recipient")?);
    let (source, recipient) = puppetmaster_feedback_actions::modify_pair(
        state,
        source_target,
        victim,
        crate::puppetmaster_effects::AttackKind::Melee,
        source,
        recipient,
    )?;
    let chance = crate::melee_skills::hit_rate(
        source.accuracy,
        recipient.evasion,
        source.level,
        recipient.level,
    );
    let landed = super::bard_sleep_actions::pet_asleep(state, pet)
        || puppetmaster_damage_actions::roll_accuracy(state, source_target, victim, chance);
    if !landed {
        puppetmaster_feedback_actions::record_hit(
            state,
            source_target,
            victim,
            crate::puppetmaster_feedback::HitOutcome::Miss,
        )?;
    }
    Ok(landed)
}
pub(super) fn incoming_hits(
    state: &mut State,
    hits: Vec<crate::native_recipient_packets::QueuedNativeHit>,
) -> Result<(), String> {
    for hit in hits {
        let pet = state.pets.player();
        if !matches!(hit.recipient, Recipient::PlayerPet { .. })
            || !pet.admits(hit.recipient)
            || !pet.placed()
            || pet.scene() != scene(state).0
            || pet.population() != scene(state).1
        {
            continue;
        }
        let enemy = hit.enemy;
        let recipient = hit.recipient;
        let amount = hit.amount;
        let amount =
            (u32::from(amount) * u32::from(state.pets.player().incoming_physical_percent()) / 100)
                .min(u32::from(u16::MAX)) as u16;
        let actual = beastmaster_actions::hurt_player_pet_from_v2(
            state,
            amount,
            false,
            Some(Target::Enemy(enemy)),
            hit.action,
            hit.attack,
            hit.area,
            hit.flavor,
            hit.role,
        )?;
        pet_defense::physical_bind_break(state, recipient, actual);
        pet_hate!(state).enmity_hurt(enemy, actual);
        if actual > 0 {
            state.pets.player_mut().grant_tp(100);
            record_dark_enemy_tp(state, enemy, 100);
        }
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::PetHit {
                pet: recipient,
                target: Target::Enemy(enemy),
                amount: actual,
                outgoing: false,
            },
        );
    }
    settle_lifecycle(state)
}

fn release_source(
    cp: &mut Checkpoint,
    area: Option<&crate::area::Definition>,
    lease: crate::pets::Lease,
) -> Result<(), String> {
    if lease.kind != Kind::Charmed {
        return Ok(());
    }
    let area = area.ok_or("Charmed pet has no source area; preserve save")?;
    if lease.scene != area.binding().scene
        || lease.population != area.identity()
        || !cp.area_combat.available(lease.actor)
    {
        return Err("Charmed source population changed; preserve save".into());
    }
    let native = lease
        .native
        .ok_or("Charmed source lost its native definition")?;
    let mut source = crate::practice::Round::for_bound_enemy(
        crate::practice::Opponent::Area(lease.actor),
        cp.health.hp.max(1),
        cp.career,
        native,
    )?;
    source.enemy_hp = lease.hp;
    source.finish(if lease.hp == 0 {
        crate::practice::Outcome::Won
    } else {
        crate::practice::Outcome::Stopped
    });
    source.validate_career(cp.career)?;
    cp.area_combat.resolve(Some(source));
    {
        let d = cp.data_mut();
        d.area_motion
            .resolve(Some(area), &d.area_combat, Some(source));
    }
    if cp
        .practice
        .is_some_and(|r| r.opponent.npc_id() == lease.actor)
    {
        cp.practice = None;
    }
    Ok(())
}
pub(super) fn settle_departure(
    cp: &mut Checkpoint,
    area: Option<&crate::area::Definition>,
) -> Result<(), String> {
    // Resolve the source before clearing its sole lease, on the candidate only.
    if let Some(lease) = cp.pets.player().lease() {
        release_source(cp, area, lease)?;
    }
    if let Some(lease) = cp.pets.hostile().lease() {
        release_source(cp, area, lease)?;
    }
    let casters: Vec<_> = cp.pets.cast_bindings().map(|b| b.caster).collect();
    for caster in casters {
        cancel_checkpoint_cast(cp, caster);
    }
    cp.puppetmaster_gear_effects.arrive();
    cp.pets.arrive();
    cp.beastmaster.arrive();
    {
        let d = cp.data_mut();
        d.pet_effects.arrive(d.pets);
    }
    Ok(())
}
fn cancel_checkpoint_cast(cp: &mut Checkpoint, caster: u32) {
    if caster == PLAYER_MELEE {
        if let Some(r) = cp.practice.as_mut() {
            r.player_swing = None;
        }
    }
    if cp
        .maat
        .job()
        .is_some_and(|j| crate::limit_break::stars::maat_actor(j) == caster)
    {
        cp.maat.cancel_cast();
        cp.maat.cancel_aim();
    }
    if caster == crate::nation_mission::finale::SEA_MONKS[1] {
        cp.fountain.cancel_cast();
    }
    cp.field_magic.cancel_cast(caster);
    cp.battle_magic.cancel_cast(caster);
    if caster >= u32::MAX - 3 && caster != PLAYER_MELEE {
        pet_offense::cancel_checkpoint_channel(cp, caster);
    }
    cp.pets.clear_cast(caster);
}
pub(super) fn cancel_bound_casts(state: &mut State, recipient: Recipient) {
    let casters: Vec<_> = state
        .pets
        .cast_bindings()
        .filter(|b| b.recipient == recipient)
        .map(|b| b.caster)
        .collect();
    for caster in casters {
        cancel_enemy_cast(state, caster);
    }
}
pub(super) fn cancel_enemy_cast(state: &mut State, caster: u32) {
    if caster == PLAYER_MELEE {
        if let Some(r) = state.practice.as_mut() {
            r.player_swing = None;
        }
    }
    if caster >= u32::MAX - 3 && caster != PLAYER_MELEE {
        pet_offense::cancel_channel(state, caster);
    }
    if state
        .maat
        .job()
        .is_some_and(|j| crate::limit_break::stars::maat_actor(j) == caster)
    {
        if let Some(spell) = state.maat.cancel_cast() {
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::MaatAction(crate::maat::Event::Interrupted(spell)),
            );
        }
    }
    if state
        .maat
        .job()
        .is_some_and(|j| crate::limit_break::stars::maat_actor(j) == caster)
    {
        if let Some(event) = state.maat.cancel_aim() {
            state
                .battle
                .push(state.clock.ticks(), crate::battle::Kind::MaatAction(event));
        }
    }
    if caster == crate::nation_mission::finale::SEA_MONKS[1] {
        if let Some(event) = state.fountain.cancel_cast() {
            state
                .battle
                .push(state.clock.ticks(), crate::battle::Kind::Fountain(event));
        }
    }
    if let Some(e) = state.field_magic.cancel_cast(caster) {
        state
            .battle
            .push(state.clock.ticks(), crate::battle::Kind::FieldMagic(e));
    }
    if let Some(e) = state.battle_magic.cancel_cast(caster) {
        state
            .battle
            .push(state.clock.ticks(), crate::battle::Kind::EnemyMagic(e));
    }
    state.pets.clear_cast(caster);
    bard_enemy_actions::interrupt(state, caster);
}
pub(super) fn release_player(state: &mut State) -> Result<bool, String> {
    release_player_with(state, true)
}
/// `active_return`: a living Charm source re-enters combat (retail). Same-
/// scene transport passes false: the player has left, so the source withdraws.
fn release_player_with(state: &mut State, active_return: bool) -> Result<bool, String> {
    let Some(lease) = state.pets.player().lease() else {
        return Ok(false);
    };
    let fallen = state
        .pets
        .player()
        .profile_reference()
        .filter(|_| lease.hp == 0)
        .map(|p| p.id);
    // Source settlement is staged and can fail without dropping the lease.
    let mut population = state.area_combat;
    let mut motion = state.area_motion;
    if lease.kind == Kind::Charmed {
        let area_owned = state.area.clone().ok_or("Charmed pet has no source area")?;
        let area = area_owned.as_ref();
        if lease.scene != area.binding().scene
            || lease.population != area.identity()
            || !population.available(lease.actor)
        {
            return Err("Charmed source population changed; preserve save".into());
        }
        let native = lease.native.ok_or("Missing charmed native identity")?;
        let mut source = crate::practice::Round::for_bound_enemy(
            crate::practice::Opponent::Area(lease.actor),
            state.health.hp.max(1),
            state.career,
            native,
        )?;
        source.enemy_hp = lease.hp;
        let mut returned = false;
        if active_return && lease.hp > 0 && state.health.hp > 0 {
            // Retail active return with the exact current HP. Mandatory
            // expiry never refuses: a refused re-admission (e.g. full
            // capacity) falls back to the predecessor withdrawal below.
            let mut staged = state.clone();
            if source.validate_career(staged.career).is_ok()
                && ambient_actions::return_native(&mut staged, source).is_ok()
            {
                *state = staged;
                population = state.area_combat;
                motion = state.area_motion;
                returned = true;
            }
        }
        if !returned {
            source.finish(if lease.hp == 0 {
                crate::practice::Outcome::Won
            } else {
                crate::practice::Outcome::Stopped
            });
            source.validate_career(state.career)?;
            population.resolve(Some(source));
            motion.resolve(Some(area), &population, Some(source));
            if state
                .practice
                .is_some_and(|r| r.opponent.npc_id() == lease.actor)
            {
                state.practice = None;
            }
        }
    }
    cancel_bound_casts(
        state,
        Recipient::PlayerPet {
            generation: lease.generation,
        },
    );
    state.area_combat = population;
    state.area_motion = motion;
    state.pets.player_mut().release();
    if lease.kind == Kind::Wyvern {
        state.dragoon.clear_pet();
    }
    let event = match fallen {
        Some(profile) => crate::battle::Kind::PetFell { profile },
        None => crate::battle::Kind::PetReleased {
            kind: lease.kind,
            source: (lease.actor != 0).then_some(lease.actor),
        },
    };
    state.battle.push(state.clock.ticks(), event);
    Ok(true)
}
pub(super) fn settle_charmed_source(state: &mut State, source: u32) -> Result<(), String> {
    // Intermediate admission gate, not a completed Charm/sleep adaptation.
    // Transfer still needs authenticated friendly generation, lease return,
    // expiry and departure contracts; retirement must not cleanse the song.
    if super::bard_sleep_actions::lullaby_active(state, Target::Enemy(source)) {
        return Err("Cannot cleanse Lullaby through an unsupported Charm transfer".into());
    }
    let pet = state.pets.player();
    let world = scene(state);
    if pet.source_actor() != Some(source)
        || pet.kind() != Some(Kind::Charmed)
        || pet.owner() != Some(Owner::Player)
        || (pet.scene(), pet.population()) != world
        || !state.area_combat.available(source)
        || state.battle_group.active()
    {
        return Err("Charmed source lacks its exclusive ordinary lease".into());
    }
    if state.mixed.owners.used() {
        let mut next = Box::new(state.clone());
        settle_native_charmed_source(&mut next, source)?;
        *state = *next;
        return Ok(());
    }
    // Transfer actual ownership before publishing a successful Charm, including
    // a parked source. No win, reward, guessed pose or new native body is made.
    state.ambient.retire(source);
    if state
        .practice
        .is_some_and(|round| round.opponent.npc_id() == source)
        && !ambient_actions::lease_primary(state, source)?
    {
        state.practice = None;
        state.auto_attack = None;
    }
    if state.selected_target == Some(source) {
        state.selected_target = None;
    }
    let target = Target::Enemy(source);
    bard_hostile_actions::retire_target(state, target);
    puppetmaster_feedback_actions::retire_target(state, target)?;
    puppetmaster_circuits_actions::retire_target(state, target)?;
    puppetmaster_toolkit_actions::retire_target(state, target)?;
    cancel_enemy_cast(state, source);
    let rounds = state.combat_rounds();
    control_ops!(state).reconcile(&rounds);
    state.field_magic.reconcile(world.0, &rounds);
    let ids: Vec<_> = rounds
        .into_iter()
        .flatten()
        .filter(|round| round.active())
        .map(|round| round.opponent.npc_id())
        .collect();
    enmity_ops!(state).retain_targets(&ids)?;
    state.weapon_skill_effects.retain(&ids);
    Ok(())
}

/// Used-native Charm transfer. The authenticated lease becomes the source's
/// sole owner: retire its hostile effects, then remove its owner record. An
/// ordinary focused source passes player focus to the first live successor
/// with the player's paid recovery; it never wins, rewards or rearms. Repeated
/// settlement of an already transferred source only re-retires (idempotent).
fn settle_native_charmed_source(state: &mut State, source: u32) -> Result<(), String> {
    use crate::native_owners::Owner as NativeOwner;
    state.validate_native_owners_with_lease_source(source)?;
    let row = state
        .native_bodies()?
        .into_iter()
        .find(|row| row.body.actor() == source);
    native_retirement_actions::retire_leased_source(state, source)?;
    if let Some(row) = row {
        if !row.body.round.active() {
            return Err("Charmed native source is not an actual live body".into());
        }
        match row.owner {
            NativeOwner::Practice => {
                let mut ended = row.body.round;
                ended.finish(crate::practice::Outcome::Stopped);
                state.practice = Some(ended);
                let mut poison = state.poison;
                poison.reconcile(state.practice);
                state.poison = poison;
                if !state.mixed.owners.advance_primary(
                    &mut state.practice,
                    &mut state.poison,
                    &mut state.battle_group,
                    &mut state.ambient,
                )? {
                    state.practice = None;
                    state.poison = Default::default();
                }
                state.auto_attack = None;
            }
            NativeOwner::AmbientLegacy(_) => {
                state
                    .ambient
                    .take_body(source)
                    .ok_or("Missing actual legacy Charm source")?;
            }
            NativeOwner::AmbientOverflow(_) => {
                if !state.mixed.owners.retire(source) {
                    return Err("Missing actual overflow Charm source".into());
                }
            }
            NativeOwner::FormationPrimary | NativeOwner::FormationOther(_) => {
                return Err("Formation members cannot transfer through Charm".into());
            }
        }
    }
    if state.selected_target == Some(source) {
        state.selected_target = None;
    }
    let rounds = state.try_combat_rounds()?;
    state
        .mixed
        .control
        .reconcile(&mut state.battle_group.controls, &rounds)?;
    state.validate_native_owners()
}

pub(super) fn settle_lifecycle(state: &mut State) -> Result<(), String> {
    puppetmaster_feedback_actions::reconcile(state)?;
    puppetmaster_circuits_actions::reconcile(state)?;
    puppetmaster_damage_actions::reconcile(state);
    puppetmaster_toolkit_actions::reconcile(state)?;
    if !state.pets.used() {
        return Ok(());
    }
    reconcile_player_receipt(state);
    if let Some(source) = state.pets.player().source_actor() {
        settle_charmed_source(state, source)?;
    }
    if state.pets.player().present()
        && (!state.pets.player().alive() || state.health.hp == 0 || !owner_job_valid(state))
    {
        release_player(state)?;
    }
    let pet = state.pets.hostile();
    if pet.present()
        && (!pet.alive()
            || !matches!(pet.owner(), Some(Owner::Hostile(id)) if state.round_for_actor(id).is_some_and(|r| r.active() && r.enemy_hp > 0 && pet.level() <= crate::melee_skills::foe_level(r))))
    {
        if let Some(Owner::Hostile(owner)) = pet.owner() {
            cancel_bound_casts(
                state,
                Recipient::HostilePet {
                    owner,
                    generation: pet.generation(),
                },
            );
        }
        state.maat.defeat_beastmaster_pet(pet.generation());
        state.maat.defeat_dragoon_pet(pet.generation());
        state.maat.defeat_summoner_pet(pet.generation());
        state.pets.hostile_mut().retire();
        state.selected_hostile_pet = None;
    }
    for hostile in [false, true] {
        let pet = if hostile {
            state.pets.hostile()
        } else {
            state.pets.player()
        };
        if pet
            .pending()
            .is_some_and(|p|target_position(state,p.target).is_none()||matches!(p.target,Target::Enemy(id) if !state.round_for_actor(id).is_some_and(|r|r.active())))
        {
            if hostile {
                state.pets.hostile_mut().cancel_action();
                state.maat.clear_summoner_pact();
            } else {
                state.pets.player_mut().cancel_action();
                state.beastmaster.clear_payment();
                state.dragoon.clear_payment();
                state.summoner.clear_payment();
            }
        }
    }
    let friendly = friendly_recipients(state);
    state.pets.hostile_mut().retain_recipients(&friendly);
    let opposing: Vec<_> = state.pets.hostile().recipient().into_iter().collect();
    state.pets.player_mut().retain_recipients(&opposing);
    let live: Vec<_> = state
        .combat_rounds()
        .into_iter()
        .flatten()
        .filter(|r| r.active())
        .map(|r| r.opponent.npc_id())
        .collect();
    pet_hate!(state).retain_enemies(&live);
    let pet_target = state.pets.player().target();
    if pet_target.is_some_and(|t| match t {
        Target::Friendly(r) => !state.pets.recipient(r),
        Target::Enemy(id) => !live.contains(&id),
    }) {
        state.pets.player_mut().set_target(None);
    }
    if state
        .dragoon
        .payment()
        .is_some_and(|p| target_position(state, p.target).is_none())
    {
        if state
            .pets
            .player()
            .pending()
            .is_some_and(|p| (201..=208).contains(&p.action))
        {
            state.pets.player_mut().cancel_action();
        }
        state.dragoon.clear_payment();
    }
    state.dragoon.reconcile(
        state.career,
        state.health.hp > 0,
        state.dragoon_rewards.merits(),
        state.pets.player(),
    );
    puppetmaster_actions::reconcile(state);
    puppetmaster_effects_actions::reconcile(state);
    puppetmaster_triggers_actions::reconcile(state);
    puppetmaster_feedback_actions::reconcile(state)?;
    puppetmaster_circuits_actions::reconcile(state)?;
    puppetmaster_damage_actions::reconcile(state);
    puppetmaster_toolkit_actions::reconcile(state)?;
    Ok(())
}

/// The most ticks a pet's fall from a ledge is followed for its landing.
const LANDING: u32 = 90;
/// A pet this far behind its following owner is brought to them, as in
/// LandSandBoat's pet controller.
const LEFT_BEHIND: f32 = 35.;
/// Standing room beside a pet's owner.
fn beside(state: &State, owner: Vec3, bodies: &[BodyObstacle]) -> Option<Vec3> {
    (0..32)
        .filter_map(|n| {
            let angle = n as f32 * std::f32::consts::TAU / 16.;
            let desired =
                owner + Vec3::new(angle.cos(), 0., angle.sin()) * if n < 16 { 2. } else { 4. };
            state
                .collision
                .ground(desired.xz(), owner.y + 1.)
                .map(|g| Vec3::new(desired.x, g.height, desired.z))
        })
        .find(|p| {
            (p.y - owner.y).abs() <= 1.
                && state.collision.can_stand(*p, 0.3)
                && !bodies.iter().any(|b| b.blocks(*p))
        })
}
fn move_pet(
    state: &mut State,
    hostile: bool,
    navigation: &mut std::collections::BTreeMap<u8, (Vec3, crate::navigation::Navigator)>,
) {
    let pet = if hostile {
        state.pets.hostile()
    } else {
        state.pets.player()
    };
    if !pet.alive()
        || pet
            .recipient()
            .is_some_and(|r| !dragoon_actions::targetable(state, r))
    {
        return;
    }
    let owner = match pet.owner() {
        Some(Owner::Player) => state.player.position,
        Some(Owner::Hostile(id)) => match control_position(state, id) {
            Some(p) => p,
            None => return,
        },
        None => return,
    };
    let mut bodies = state.area.as_ref().map_or_else(Vec::new, |a| {
        state
            .area_motion
            .bodies_filtered(a, |id| state.npc_visible(id))
    });
    bodies.push(BodyObstacle {
        feet: state.player.position,
        radius: 0.3,
        height: 1.8,
    });
    for m in state.career.party().members() {
        let a = state.party_battle.actor(m);
        if a.placed && a.hp > 0 {
            bodies.push(BodyObstacle {
                feet: a.position,
                radius: 0.3,
                height: 1.8,
            });
        }
    }
    let other = if hostile {
        state.pets.player()
    } else {
        state.pets.hostile()
    };
    if other.alive() && other.placed() {
        bodies.push(BodyObstacle {
            feet: other.position(),
            radius: 0.3,
            height: 1.8,
        });
    }
    let (scene, population) = scene(state);
    if !pet.placed() || pet.scene() != scene {
        let position = beside(state, owner, &bodies);
        if let Some(position) = position {
            let p = if hostile {
                state.pets.hostile_mut()
            } else {
                state.pets.player_mut()
            };
            p.place(scene, population, position, 0.);
        }
        return;
    }
    if super::bard_sleep_actions::pet_blocked(state, pet)
        || pet
            .recipient()
            .is_some_and(|r| state.beastmaster.terror(scene, Target::Friendly(r)))
        || pet.remaining(Status::Bind) > 0
        || pet.pending().is_some()
        || pet.order() == crate::pets::Order::Stay
    {
        return;
    }
    let target = pet.target().and_then(|t| target_position(state, t));
    let goal = puppetmaster_actions::movement_goal(state, pet, owner).unwrap_or_else(|| {
        if pet.order() == crate::pets::Order::Attack {
            target.unwrap_or(owner)
        } else {
            owner + Vec3::new(-1.5, 0., 1.5)
        }
    });
    let distance = pet.position().xz().distance(goal.xz());
    if distance <= if target.is_some() { 1.8 } else { 0.6 } {
        return;
    }
    let following = !hostile && pet.order() != crate::pets::Order::Attack;
    if following && distance >= LEFT_BEHIND {
        if let Some(position) = beside(state, owner, &bodies) {
            let heading = pet.heading();
            state.pets.player_mut().set_position(position, heading);
        }
        return;
    }
    // ENGINE: it keeps up with the session's movement speed, and catches up
    // when it has fallen behind.
    let stride = if following {
        let behind = if distance > 4. { 125 } else { 100 };
        u32::from(pet.movement_percent())
            * u32::from(state.session_rules.movement_percent().max(100))
            / 100
            * behind
            / 100
    } else {
        pet.movement_percent().into()
    };
    // The route graph reaches sixteen yalms: a farther goal is walked towards.
    const STAGE: f32 = 10.;
    let goal = if distance > STAGE {
        pet.position().lerp(goal, STAGE / distance)
    } else {
        goal
    };
    let key = u8::from(hostile);
    // The route graph lies round a point of a fixed lattice near the pet, so
    // a restored pet takes the very same way.
    const LATTICE: Vec3 = Vec3::new(8., 4., 8.);
    let home = (pet.position() / LATTICE).round() * LATTICE;
    let build = || {
        let world = state.collision.clone();
        let navigator = crate::navigation::Navigator::new(world, home, vec![]);
        (home, navigator)
    };
    let entry = navigation.entry(key).or_insert_with(build);
    if entry.0 != home {
        *entry = build();
    }
    // Off the graph the pet walks straight on, as far as the ground lets it.
    let waypoint = entry.1.waypoint(pet.position(), goal).unwrap_or(goal);
    let delta = waypoint - pet.position();
    let yaw = (-delta.x).atan2(-delta.z);
    let mut body = Player::new(pet.position());
    body.tick_with_stride(
        &state.collision,
        Vec2::Y,
        (yaw, stride as f32 / 100.),
        1. / 60.,
        &bodies,
    );
    // ENGINE: a pet keeps no fall of its own between ticks: it lands from a
    // ledge at once, where steering on would have landed it.
    for _ in 0..LANDING {
        if !body.motion.airborne() {
            break;
        }
        body.tick_with_stride(
            &state.collision,
            Vec2::Y,
            (yaw, stride as f32 / 100.),
            1. / 60.,
            &bodies,
        );
    }
    // ENGINE: in a spot too tight for the route graph, with a wall on the
    // straight way, it would stand there for good: it comes to its master.
    let pinned = body.motion.airborne() || body.position.distance_squared(pet.position()) < 1e-8;
    if pinned && !hostile && pet.position().distance(owner) > 4. {
        if let Some(position) = beside(state, owner, &bodies) {
            let heading = pet.heading();
            state.pets.player_mut().set_position(position, heading);
        }
        return;
    }
    if !body.motion.airborne() {
        let p = if hostile {
            state.pets.hostile_mut()
        } else {
            state.pets.player_mut()
        };
        p.set_position(body.position, body.heading);
    }
}
/// The melee reach to `target`: a monster's by its size
/// (`crate::monster_size`), any other body's the default.
pub(super) fn melee_reach(target: Target) -> f32 {
    match target {
        Target::Enemy(id) => crate::monster_size::melee_reach(id),
        Target::Friendly(_) => crate::monster_size::DEFAULT_REACH,
    }
}
pub(super) fn target_position(state: &State, target: Target) -> Option<Vec3> {
    match target {
        Target::Enemy(id) if !dragoon_actions::npc_targetable(state, id) => return None,
        Target::Friendly(r) if !dragoon_actions::targetable(state, r) => return None,
        _ => {}
    }
    match target {
        Target::Enemy(id) => state
            .round_for_actor(id)
            .filter(|r| r.active())
            .and_then(|_| control_position(state, id)),
        Target::Friendly(Recipient::Player) => {
            (state.health.hp > 0).then_some(state.player.position)
        }
        Target::Friendly(Recipient::Companion(m)) => {
            let a = state.party_battle.actor(m);
            (state.career.party().is_active(m) && a.hp > 0 && a.placed).then_some(a.position)
        }
        Target::Friendly(r @ Recipient::PlayerPet { .. }) => state
            .pets
            .player()
            .admits(r)
            .then(|| state.pets.player().position()),
        Target::Friendly(r @ Recipient::HostilePet { .. }) => state
            .pets
            .hostile()
            .admits(r)
            .then(|| state.pets.hostile().position()),
    }
}
pub(super) fn tick(
    state: &mut State,
    navigation: &mut std::collections::BTreeMap<u8, (Vec3, crate::navigation::Navigator)>,
) -> Result<bool, String> {
    if !state.pets.used() {
        return Ok(false);
    }
    settle_lifecycle(state)?;
    if state.bard_sleep_available {
        for pet in [state.pets.player(), state.pets.hostile()] {
            if super::bard_sleep_actions::pet_asleep(state, pet) && pet.pending().is_some() {
                if let Some(recipient) = pet.recipient() {
                    cancel_bard_sleep(state, recipient)?;
                }
            }
        }
    }
    let mut incoming = false;
    let player_recipient = state.pets.player().recipient();
    let hostile_recipient = state.pets.hostile().recipient();
    let player_tick = state.pets.player_mut().tick();
    let hostile_tick = state.pets.hostile_mut().tick();
    puppetmaster_trial_runtime_actions::after_pet_clock(state)?;
    if let Some(r) = player_recipient {
        pet_offense::periodic_pet_damage(
            state,
            r,
            player_tick.poison.saturating_add(player_tick.dot),
            false,
        )?;
    }
    if let Some(r) = hostile_recipient {
        pet_offense::periodic_pet_damage(
            state,
            r,
            hostile_tick.poison.saturating_add(hostile_tick.dot),
            true,
        )?;
    }
    if player_tick.expired {
        release_player(state)?;
    }
    if hostile_tick.expired {
        state.pets.hostile_mut().retire();
    }
    settle_lifecycle(state)?;
    // An enemy owner's pet has its own generation and chooses the current real
    // friendly recipient, without creating a fake NPC or extra reward round.
    let hostile = state.pets.hostile();
    if hostile.alive() && hostile.pending().is_none() {
        if let Some(Owner::Hostile(_owner)) = hostile.owner() {
            let eligible: Vec<_> = friendly_recipients(state)
                .into_iter()
                .filter(|r| dragoon_actions::targetable(state, *r))
                .collect();
            if hostile.placed()
                && eligible.contains(&Recipient::Player)
                && hostile.recipient_entry(Recipient::Player).is_none()
            {
                state
                    .pets
                    .hostile_mut()
                    .enmity_recipient(Recipient::Player, 1, 0)?;
            }
            let target = state
                .pets
                .hostile()
                .recipient_victim(&eligible)
                .or_else(|| eligible.first().copied())
                .unwrap_or(Recipient::Player);
            state
                .pets
                .hostile_mut()
                .set_target(Some(Target::Friendly(target)));
            state
                .pets
                .hostile_mut()
                .set_order(crate::pets::Order::Attack);
        }
    }
    move_pet(state, false, navigation);
    move_pet(state, true, navigation);
    avatar_actions::after_movement(state)?;
    for hostile in [false, true] {
        let pet = if hostile {
            state.pets.hostile()
        } else {
            state.pets.player()
        };
        if !pet.alive()
            || !pet.placed()
            || super::bard_sleep_actions::pet_blocked(state, pet)
            || pet.recipient().is_some_and(|r| {
                state
                    .beastmaster
                    .terror(scene(state).0, Target::Friendly(r))
            })
        {
            continue;
        }
        if pet
            .recipient()
            .is_some_and(|r| !dragoon_actions::targetable(state, r))
        {
            if hostile {
                state.pets.hostile_mut().cancel_action();
                state.maat.clear_summoner_pact();
            } else {
                state.pets.player_mut().cancel_action();
                state.dragoon.clear_payment();
                state.summoner.clear_payment();
            }
            continue;
        }
        if pet.pending().is_some_and(|p| p.remaining == 0) {
            let pending = if hostile {
                state.pets.hostile_mut()
            } else {
                state.pets.player_mut()
            }
            .take_ready_action();
            if let Some(pending) = pending {
                incoming |= impact(state, hostile, pet, pending)?;
            }
        }
        let pet = if hostile {
            state.pets.hostile()
        } else {
            state.pets.player()
        };
        if puppetmaster_actions::begin_ready_action(state, hostile)? {
            continue;
        }
        if hostile && avatar_actions::begin_maat_ready_pact(state)? {
            continue;
        }
        if pet.order() != crate::pets::Order::Attack
            || pet.pending().is_some()
            || pet.recovery() > 0
            || !hostile && state.dragoon.payment().is_some()
            || !hostile && state.summoner.payment().is_some()
            || !hostile
                && pet
                    .profile_reference()
                    .and_then(|p| crate::summoner::Summon::from_profile(p.id))
                    .is_some_and(|s| s.spirit() || s.terminal())
            || pet
                .recipient()
                .is_some_and(|r| !dragoon_actions::targetable(state, r))
        {
            continue;
        }
        let Some(target) = pet.target() else {
            continue;
        };
        if !target_position(state, target)
            .is_some_and(|p| reaches(state, pet.position(), p, melee_reach(target)))
        {
            continue;
        }
        if pet.remaining(Status::Paralyze) > 0 && state.tactical.skills.roll(20) {
            continue;
        }
        let base_cycle =
            puppetmaster_actions::melee_cycle(state, pet, pet.melee_cycle(pet.profile()?.cycle));
        let base_cycle = if pet.kind() != Some(Kind::Automaton) {
            pet.recipient().map_or(base_cycle, |r| {
                puppetmaster_circuits_shared::slow_cycle(state, Target::Friendly(r), base_cycle)
            })
        } else {
            base_cycle
        };
        let cycle = if pet.remaining(Status::Slow) > 0 {
            base_cycle.saturating_add(base_cycle / 4)
        } else {
            base_cycle
        };
        let p = if hostile {
            state.pets.hostile_mut()
        } else {
            state.pets.player_mut()
        };
        if hostile
            && state.maat.job() == Some(crate::jobs::Job::Beastmaster)
            && state.maat.beastmaster_pet_generation() == Some(pet.generation())
            && pet.tp() >= 1000
            && pet.recast(0) == 0
        {
            let m = crate::beastmaster::MoveId::FootKick.definition();
            if p.begin_action(100, target, m.windup, m.recovery, 0, 1000) {
                p.pay_clock(0, 120 * 60);
            }
        } else {
            p.begin_action(MELEE, target, 15, cycle, 0, 0);
        }
    }
    settle_lifecycle(state)?;
    Ok(incoming)
}
fn impact(
    state: &mut State,
    hostile: bool,
    pet: crate::pets::State,
    pending: crate::pets::Pending,
) -> Result<bool, String> {
    let hp_before_pup = state.health.hp;
    if puppetmaster_actions::impact(state, hostile, pet, pending)? {
        return Ok(state.health.hp < hp_before_pup);
    }
    let hp_before_avatar = state.health.hp;
    if avatar_actions::impact(state, hostile, pet, pending)? {
        return Ok(state.health.hp < hp_before_avatar);
    }
    if !hostile && wyvern_actions::resolve_breath(state, pet, pending)? {
        return Ok(false);
    }
    if !hostile && beastmaster_actions::resolve_move(state, pet, pending)? {
        return Ok(false);
    }
    if hostile {
        let (actual, player_hit) = pet_defense::npc_physical_impact(state, pet, pending)?;
        if actual > 0 {
            state.pets.hostile_mut().grant_tp(100);
            if let Target::Friendly(recipient) = pending.target {
                let cap = match recipient {
                    Recipient::Player => state.resource_caps().hp,
                    Recipient::Companion(m) => state.party_battle.member_caps(m).hp,
                    Recipient::PlayerPet { .. } => {
                        state.puppetmaster_pet_caps(state.pets.player()).hp
                    }
                    _ => 1,
                };
                state
                    .pets
                    .hostile_mut()
                    .recipient_hurt_with_cap(recipient, actual, cap);
            }
        }
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::PetHit {
                pet: pet.recipient().expect("admitted living source pet"),
                target: pending.target,
                amount: actual,
                outgoing: true,
            },
        );
        settle_lifecycle(state)?;
        return Ok(player_hit);
    }
    if pending.action != MELEE
        || !matches!(
            pending.target,
            Target::Enemy(_) | Target::Friendly(Recipient::HostilePet { .. })
        )
        || pending.generation != pet.generation()
        || pending.scene != scene(state).0
        || !target_position(state, pending.target)
            .is_some_and(|p| reaches(state, pet.position(), p, melee_reach(pending.target)))
    {
        return Ok(false);
    }
    let source = fighter_with_effects(state, pet)?;
    let target_fighter = match pending.target {
        Target::Enemy(id) => {
            let Some(r) = state.round_for_actor(id).filter(|r| r.active()) else {
                return Ok(false);
            };
            crate::physical::enemy(state, r)
        }
        Target::Friendly(Recipient::Player) => crate::physical::player(state),
        Target::Friendly(Recipient::Companion(m)) => crate::physical::companion(state, m),
        Target::Friendly(Recipient::PlayerPet { .. }) => {
            fighter_with_effects(state, state.pets.player())?
        }
        Target::Friendly(Recipient::HostilePet { .. }) => {
            fighter_with_effects(state, state.pets.hostile())?
        }
    };
    let chance = crate::melee_skills::hit_rate(
        source.accuracy,
        target_fighter.evasion,
        source.level,
        target_fighter.level,
    );
    let amount = if puppetmaster_damage_actions::roll_accuracy(
        state,
        Target::Friendly(pet.recipient().ok_or("Missing actual PET source")?),
        pending.target,
        chance,
    ) {
        crate::physical::resolve(source, target_fighter, &mut state.tactical.skills)
    } else {
        0
    };
    let actual = match pending.target {
        Target::Enemy(id) => {
            let mut round = state.round_for_actor(id).expect("rechecked enemy target");
            let actual = round.support_damage(amount);
            store_control_round(state, round)?;
            if actual > 0 {
                pet_hate!(state).enmity_damage(id, actual)?;
                hurt_control_target(state, id, true);
                if pet.kind() == Some(Kind::Wyvern) {
                    enemy_tp::add(state, Target::Enemy(id), 45)?;
                } else {
                    record_dark_enemy_tp(state, id, 60);
                }
            }
            if round.outcome == crate::practice::Outcome::Won
                && state.practice.is_some_and(|r| r.opponent == round.opponent)
            {
                award_victory(state)?;
            } else {
                award_control_secondary(state, round)?;
            }
            actual
        }
        Target::Friendly(Recipient::Player) => {
            let before = state.health.hp;
            hurt_player(state, amount);
            let actual = before - state.health.hp;
            if actual > 0 {
                let delay = pet.profile()?.cycle;
                samurai_normal_tp(
                    (store_tp_bonus(state), &mut state.tactical),
                    state.samurai,
                    state.career,
                    false,
                    actual,
                    delay,
                    0,
                );
            }
            actual
        }
        Target::Friendly(Recipient::Companion(m)) => {
            match state
                .party_battle
                .hurt_physical(m, amount, state.tactical.skills.enabled())
            {
                crate::party_battle::Event::Hurt(_, actual) => actual,
                _ => 0,
            }
        }
        Target::Friendly(Recipient::PlayerPet { .. }) => {
            let actual = beastmaster_actions::hurt_player_pet_from_v2(
                state,
                amount,
                false,
                pet.recipient().map(Target::Friendly),
                pending.action,
                AttackKind::Melee,
                false,
                pet.kind().map_or(
                    crate::puppetmaster_damage::DamageFlavor::Unknown,
                    crate::puppetmaster_damage_catalog::pet_melee,
                ),
                crate::puppetmaster_damage::PacketRole::Primary,
            )?;
            if actual > 0 {
                state.pets.player_mut().grant_tp(100);
            }
            actual
        }
        Target::Friendly(Recipient::HostilePet { .. }) => {
            let amount =
                puppetmaster_actions::incoming_damage(state, state.pets.hostile(), amount, false);
            let actual = apply_pet_damage(
                state,
                state.pets.hostile(),
                crate::puppetmaster_effects::Incoming {
                    attack: AttackKind::Melee,
                    event: state.clock.ticks().saturating_add(1),
                    source: pet.recipient().map(Target::Friendly),
                    action: pending.action,
                    kind: crate::puppetmaster_effects::DamageKind::Physical,
                    amount,
                    area: false,
                    retaliation: false,
                },
            )?;
            if actual > 0 {
                state
                    .pets
                    .hostile_mut()
                    .grant_tp(if pet.kind() == Some(Kind::Wyvern) {
                        75
                    } else {
                        100
                    });
                state.pets.hostile_mut().enmity_recipient(
                    pet.recipient().unwrap(),
                    actual.saturating_mul(2),
                    actual.saturating_mul(6),
                )?;
            }
            actual
        }
    };
    if hostile && actual > 0 {
        if let Target::Friendly(recipient) = pending.target {
            let cap = match recipient {
                Recipient::Player => state.resource_caps().hp,
                Recipient::Companion(m) => state.party_battle.member_caps(m).hp,
                Recipient::PlayerPet { .. } => state.puppetmaster_pet_caps(state.pets.player()).hp,
                _ => 1,
            };
            state
                .pets
                .hostile_mut()
                .recipient_hurt_with_cap(recipient, actual, cap);
        }
    }
    let own = if hostile {
        state.pets.hostile_mut()
    } else {
        state.pets.player_mut()
    };
    if actual > 0 {
        own.grant_tp(60);
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::PetHit {
            pet: pet.recipient().expect("living source"),
            target: pending.target,
            amount: actual,
            outgoing: true,
        },
    );
    Ok(hostile && pending.target == Target::Friendly(Recipient::Player) && actual > 0)
}

pub(super) fn validate_checkpoint(cp: &Checkpoint, scene: u64) -> Result<(), String> {
    cp.pets.validate(cp.career, cp.health.hp > 0)?;
    avatar_actions::validate_checkpoint(cp, scene)?;
    let rounds = cp.combat_rounds();
    for pet in [cp.pets.player(), cp.pets.hostile()] {
        if pet.familiar_remaining() > 0 {
            let paid = match pet.owner() {
                Some(Owner::Player) => {
                    cp.beastmaster.familiar_generation() == Some(pet.generation())
                        && cp
                            .beastmaster
                            .remaining(crate::beastmaster::Ability::Familiar)
                            == pet.familiar_remaining()
                        && cp.beastmaster.recast(crate::beastmaster::Ability::Familiar) > 0
                }
                Some(Owner::Hostile(_)) => {
                    cp.maat.beastmaster_pet_generation() == Some(pet.generation())
                        && cp.maat.beastmaster_familiar_used()
                        && cp.maat.beastmaster_familiar_remaining() == pet.familiar_remaining()
                }
                None => false,
            };
            if !paid {
                return Err(
                    "Familiar requires its earned Beastmaster SP receipt; preserve save".into(),
                );
            }
        }
        if !pet.present() {
            continue;
        }
        if pet.placed() && (pet.scene() != scene || pet.population() != cp.area_identity) {
            return Err("Pet placement differs from its saved world; preserve save".into());
        }
        if let Some(Owner::Hostile(owner)) = pet.owner() {
            let source = rounds
                .iter()
                .flatten()
                .find(|r| r.opponent.npc_id() == owner && r.active() && r.enemy_hp > 0)
                .ok_or("Hostile pet owner is no longer a living saved opponent")?;
            if pet.level() > crate::melee_skills::foe_level(*source) {
                return Err(
                    "Hostile pet exceeds its actual native owner's level; preserve save".into(),
                );
            }
        }
        if let Some(actor) = pet.source_actor() {
            let native = pet.native().ok_or("Pet source lacks native identity")?;
            // Explicit reviewed ordinary animal bindings; names never grant Charm.
            if ![
                1, 2, 3, 4, 10, 11, 12, 13, 14, 15, 19, 21, 30, 32, 33, 34, 35, 85, 86, 87, 88,
                3008, 3009, 3010, 3011, 3013, 3014, 3015, 3016,
            ]
            .contains(&native.id)
                || crate::enemies::builtin()?.actor(actor)?.reference != native
                || !cp.area_combat.available(actor)
                || pet.scene() != scene
                || pet.population() != cp.area_identity
                || rounds
                    .iter()
                    .flatten()
                    .any(|r| r.opponent.npc_id() == actor)
            {
                return Err(
                    "Charmed source is not an exclusive unrewarded ordinary actor; preserve save"
                        .into(),
                );
            }
        }
        if let Some(pending) = pet.pending() {
            let direction = if pet.kind() == Some(Kind::Automaton)
                && pet
                    .profile_reference()
                    .is_some_and(|r| (38..=61).contains(&r.id))
                && (puppetmaster_trial_runtime_actions::owns_checkpoint(
                    cp,
                    matches!(pet.owner(), Some(Owner::Hostile(_))),
                    pending,
                ) || puppetmaster_toolkit_actions::owns_checkpoint(
                    cp,
                    matches!(pet.owner(), Some(Owner::Hostile(_))),
                    pending,
                ) || crate::puppetmaster::Action::decode(pending.action).is_some()
                    || pending.action == 466 && cp.puppetmaster_effects.adopted()
                    || pending.action == 467 && cp.puppetmaster_triggers.adopted()
                    || cp.puppetmaster_circuits.adopted()
                        && puppetmaster_circuits_actions::owns_checkpoint(
                            cp,
                            matches!(pet.owner(), Some(Owner::Hostile(_))),
                            pending,
                        )
                    || cp.puppetmaster_feedback.adopted()
                        && crate::puppetmaster_feedback_catalog::ws(pending.action).is_some())
            {
                true // The dedicated PUP validator checks paid target direction and eligibility.
            } else {
                match pet.owner() {
                    Some(Owner::Player) if pending.action == MELEE => matches!(
                        pending.target,
                        Target::Enemy(_) | Target::Friendly(Recipient::HostilePet { .. })
                    ),
                    Some(Owner::Player) => {
                        matches!(pending.action, 100..=199)
                            || matches!(pending.action, 300..=378 | 390..=397)
                                && pet.kind() == Some(Kind::Avatar)
                            || matches!(pending.action, 201..=208)
                                && pet.kind() == Some(Kind::Wyvern)
                                && cp.dragoon.generation() == pet.generation()
                    }
                    Some(Owner::Hostile(_)) => {
                        matches!(
                            pending.target,
                            Target::Friendly(
                                Recipient::Player
                                    | Recipient::Companion(_)
                                    | Recipient::PlayerPet { .. }
                            )
                        ) && matches!(pending.action, 1 | 100 | 300..=378)
                            || pet.kind() == Some(Kind::Avatar)
                                && matches!(pending.action, 300..=378)
                                && cp.maat.job() == Some(crate::jobs::Job::Summoner)
                                && pending.target
                                    == Target::Enemy(crate::limit_break::stars::SUMMONER_MAAT)
                    }
                    None => false,
                }
            };
            let live = match pending.target {
                Target::Enemy(id) => rounds
                    .iter()
                    .flatten()
                    .any(|r| r.active() && r.opponent.npc_id() == id),
                Target::Friendly(r) => match r {
                    Recipient::Player => cp.health.hp > 0,
                    Recipient::Companion(m) => {
                        cp.career.party().is_active(m)
                            && cp.party_battle.actor(m).placed
                            && cp.party_battle.actor(m).hp > 0
                    }
                    _ => cp.pets.recipient(r),
                },
            };
            if !direction || !live {
                return Err("Pet pending action has no permitted living recipient".into());
            }
        }
        if let Some(Target::Enemy(id)) = pet.target() {
            if !rounds
                .iter()
                .flatten()
                .any(|r| r.opponent.npc_id() == id && r.active())
            {
                return Err("Pet target has no active bound enemy".into());
            }
        }
        if let Some(Target::Friendly(r)) = pet.target() {
            if !cp.pets.recipient(r) {
                return Err("Pet target generation changed".into());
            }
        }
    }
    if cp
        .pets
        .hostile()
        .recipient_entry(Recipient::Player)
        .is_some()
        && cp.health.hp == 0
    {
        return Err("NPC pet retains threat on a dead player".into());
    }
    for m in crate::party::Member::ALL {
        let a = cp.party_battle.actor(m);
        if cp
            .pets
            .hostile()
            .recipient_entry(Recipient::Companion(m))
            .is_some()
            && (!cp.career.party().is_active(m) || !a.placed || a.hp == 0)
        {
            return Err("NPC pet threat references an unavailable companion".into());
        }
    }
    for binding in cp.pets.cast_bindings() {
        if binding.caster == PLAYER_MELEE && binding.spell == PLAYER_MELEE_SPELL {
            if !matches!(binding.recipient, Recipient::HostilePet { .. })
                || cp.practice.and_then(|r| r.player_swing) != Some(binding.elapsed)
                || !cp.pets.hostile().admits(binding.recipient)
            {
                return Err(
                    "Saved player pet-target channel differs from its actual melee swing".into(),
                );
            }
            continue;
        }
        if binding.caster >= u32::MAX - 3 {
            continue;
        }
        let meta = enemy_cast_meta(
            cp.battle_magic,
            cp.field_magic,
            cp.maat,
            cp.fountain,
            binding.caster,
        );
        let native_aim = crate::native_recipient_packets::Aim::decode(binding.spell).is_ok();
        let fountain = binding.caster == crate::nation_mission::finale::SEA_MONKS[1];
        let target = if fountain {
            match binding.recipient {
                Recipient::Player | Recipient::PlayerPet { .. } => Some(0),
                Recipient::Companion(m) => Some(m as u8),
                _ => None,
            }
        } else {
            Some(0)
        };
        let permitted = match binding.recipient {
            Recipient::Player => (native_aim || fountain) && cp.health.hp > 0,
            Recipient::Companion(m) => {
                let a = cp.party_battle.actor(m);
                fountain
                    && cp.career.party().is_active(m)
                    && a.placed
                    && a.hp > 0
                    && cp.party_battle.placement_scene() == scene
            }
            Recipient::PlayerPet { .. } => {
                let pet = cp.pets.player();
                pet.admits(binding.recipient)
                    && pet.placed()
                    && pet.scene() == scene
                    && pet.population() == cp.area_identity
                    && cp.health.hp > 0
            }
            _ => false,
        };
        if !permitted
            || target.is_none()
            || meta != target.map(|target| (binding.spell, binding.elapsed, target))
            || native_aim
                && !cp.maat.job().is_some_and(|job| {
                    crate::limit_break::stars::maat_actor(job) == binding.caster
                        && match crate::native_recipient_packets::Aim::decode(binding.spell) {
                            Ok(crate::native_recipient_packets::Aim::Ranged { .. }) => {
                                job == crate::jobs::Job::Ranger
                            }
                            Ok(crate::native_recipient_packets::Aim::Samurai { .. }) => {
                                job == crate::jobs::Job::Samurai
                            }
                            _ => false,
                        }
                })
        {
            return Err(
                "Pet recipient ledger differs from its actual paid native action; preserve save"
                    .into(),
            );
        }
    }
    Ok(())
}
pub(super) fn validate_geometry(
    cp: &Checkpoint,
    area: Option<&crate::area::Definition>,
    world: &crate::collision::CollisionWorld,
) -> Result<(), String> {
    for pet in [cp.pets.player(), cp.pets.hostile()] {
        if let Some(source) = pet.source_actor() {
            if area
                .and_then(|a| a.actor(source))
                .is_none_or(|a| a.role != crate::area::Role::Hostile)
            {
                return Err(
                    "Charmed pet source is absent from the loaded hostile population".into(),
                );
            }
        }
        if pet.placed()
            && (!world.can_stand(pet.position(), 0.3)
                || !world
                    .ground(pet.position().xz(), pet.position().y + 1.)
                    .is_some_and(|g| (g.height - pet.position().y).abs() <= 0.15))
        {
            return Err("Saved pet lacks a supported independent standing position".into());
        }
    }
    Ok(())
}
fn enemy_cast_meta(
    bms: crate::battle_magic::State,
    nfc: crate::field_magic::State,
    maat: crate::maat::Duel,
    fountain: crate::nation_mission::finale::fountain::Pair,
    caster: u32,
) -> Option<(u16, u16, u8)> {
    if caster == crate::nation_mission::finale::SEA_MONKS[1] {
        if let Some((spell, elapsed, target)) = fountain.paid_cast() {
            return Some((spell.native_id(), elapsed, target));
        }
    }
    if let Some((s, e, t)) = bms.casting(caster) {
        return Some((s as u16, e, t));
    }
    if let Some((s, e, t)) = nfc.casting(caster) {
        return Some((s as u16, e, t));
    }
    if maat
        .job()
        .is_some_and(|j| crate::limit_break::stars::maat_actor(j) == caster)
    {
        use crate::native_recipient_packets::Aim;
        if let Some((eagle_eye, remaining)) = maat.ranger_aim() {
            return Some((
                Aim::Ranged { eagle_eye }.tag(),
                crate::maat::RANGER_AIM.saturating_sub(remaining),
                0,
            ));
        }
        if let Some((strike, remaining)) = maat.samurai_aim() {
            return Some((
                Aim::Samurai { strike }.tag(),
                crate::maat::SAMURAI_AIM.saturating_sub(remaining),
                0,
            ));
        }
        let c = maat.casting()?;
        let total = if c.quick {
            1
        } else {
            c.spell.definition().casting_ticks
        };
        return Some((c.spell as u16, total.saturating_sub(c.remaining), 0));
    }
    None
}
fn native_recipient_live(state: &State, recipient: Recipient) -> bool {
    match recipient {
        Recipient::Player => state.health.hp > 0,
        Recipient::Companion(m) => {
            let a = state.party_battle.actor(m);
            state.career.party().is_active(m)
                && a.placed
                && a.hp > 0
                && state.party_battle.placement_scene() == scene(state).0
        }
        Recipient::PlayerPet { .. } => {
            let p = state.pets.player();
            state.health.hp > 0
                && p.admits(recipient)
                && p.placed()
                && p.scene() == scene(state).0
                && p.population() == scene(state).1
        }
        _ => false,
    }
}
pub(super) fn prepare_enemy_casts(state: &mut State) {
    let stale: Vec<_> = state
        .pets
        .cast_bindings()
        .filter(|b| {
            b.caster < u32::MAX - 3
                && (!native_recipient_live(state, b.recipient)
                    || enemy_cast_meta(
                        state.battle_magic,
                        state.field_magic,
                        state.maat,
                        state.fountain,
                        b.caster,
                    )
                    .is_none_or(|(s, _, _)| s != b.spell))
        })
        .map(|b| b.caster)
        .collect();
    for caster in stale {
        cancel_enemy_cast(state, caster);
    }
}
pub(super) fn cast_pet(state: &State, caster: u32) -> Option<crate::pets::State> {
    if let Some((spell, _, _)) = enemy_cast_meta(
        state.battle_magic,
        state.field_magic,
        state.maat,
        state.fountain,
        caster,
    ) {
        let r = state.pets.cast_recipient(caster, spell)?;
        return state.pets.player().admits(r).then_some(state.pets.player());
    }
    defender(state, caster)
}
pub(super) fn finish_enemy_casts(state: &mut State) {
    let bindings: Vec<_> = state.pets.cast_bindings().collect();
    for b in bindings {
        if b.caster >= u32::MAX - 3 {
            continue;
        }
        if let Some((spell, elapsed, _)) = enemy_cast_meta(
            state.battle_magic,
            state.field_magic,
            state.maat,
            state.fountain,
            b.caster,
        ) {
            state.pets.advance_cast(b.caster, spell, elapsed);
        } else {
            state.pets.clear_cast(b.caster);
        }
    }
}
pub(super) fn enemy_magic_event(
    state: &mut State,
    event: crate::battle_magic::Event,
    candidates: &[(u32, Option<crate::pets::State>)],
) -> Result<bool, String> {
    use crate::battle_magic::{Event, Spell};
    match event {
        Event::Cast(caster, spell, _) => {
            if let Some(pet) = candidates
                .iter()
                .find(|(id, _)| *id == caster)
                .and_then(|(_, p)| *p)
            {
                if let Err(error) = state.pets.bind_cast(
                    caster,
                    spell as u16,
                    0,
                    pet.recipient().expect("living pet"),
                ) {
                    // Even an internal capacity fault must not leave the paid
                    // cast aimed at its legacy placeholder player0. Cancellation
                    // retains the actual spent MP and every existing recast.
                    if let Some(interrupted) = state.battle_magic.cancel_cast(caster) {
                        state.battle.push(
                            state.clock.ticks(),
                            crate::battle::Kind::EnemyMagic(interrupted),
                        );
                    }
                    return Err(error);
                }
            }
            Ok(false)
        }
        Event::Interrupted(caster, _) => {
            state.pets.clear_cast(caster);
            Ok(false)
        }
        Event::Impact(caster, spell, old_target, amount) => {
            let bound = state.pets.cast_recipient(caster, spell as u16);
            let pet = state.pets.player();
            if spell == Spell::SleepgaII && pet.alive() && pet.placed() {
                let center = match bound {
                    Some(r @ Recipient::PlayerPet { .. }) if pet.admits(r) => Some(pet.position()),
                    _ if old_target == 0 => Some(state.player.position),
                    _ => crate::party::Member::decode(old_target)
                        .ok()
                        .map(|m| state.party_battle.actor(m).position),
                };
                if center.is_some_and(|p| reaches(state, p, pet.position(), 10.)) {
                    if let Some(recipient) = pet.recipient() {
                        apply_sleep(
                            state,
                            recipient,
                            crate::spellbook::Spell::SleepgaII,
                            5400,
                            0,
                        );
                    }
                }
            }
            state.pets.clear_cast(caster);
            let Some(recipient @ Recipient::PlayerPet { .. }) = bound else {
                return Ok(false);
            };
            // Exact generation and actual position are rechecked at impact.
            if !pet.admits(recipient)
                || !control_position(state, caster)
                    .is_some_and(|p| reaches(state, p, pet.position(), 20.))
            {
                return Ok(true);
            }
            if spell != Spell::SleepgaII {
                let actual = beastmaster_actions::hurt_player_pet_from_v2(
                    state,
                    amount,
                    true,
                    Some(Target::Enemy(caster)),
                    spell as u16,
                    AttackKind::Spell,
                    spell == Spell::SleepgaII,
                    match spell {
                        Spell::Freeze => crate::puppetmaster_damage::DamageFlavor::Magical(Some(
                            crate::skillchains::Element::Ice,
                        )),
                        Spell::Stone => crate::puppetmaster_damage::DamageFlavor::Magical(Some(
                            crate::skillchains::Element::Earth,
                        )),
                        Spell::SleepgaII => crate::puppetmaster_damage::DamageFlavor::Unknown,
                    },
                    crate::puppetmaster_damage::PacketRole::Primary,
                )?;
                pet_hate!(state).enmity_hurt(caster, actual);
                if actual > 0 {
                    state.pets.player_mut().grant_tp(100);
                    record_dark_enemy_tp(state, caster, 100);
                }
                state.battle.push(
                    state.clock.ticks(),
                    crate::battle::Kind::PetHit {
                        pet: recipient,
                        target: Target::Enemy(caster),
                        amount: actual,
                        outgoing: false,
                    },
                );
                settle_lifecycle(state)?;
            }
            Ok(true)
        }
        _ => Ok(false),
    }
}

pub(super) fn player_melee_recipient(state: &State) -> Option<Recipient> {
    state.pets.cast_recipient(PLAYER_MELEE, PLAYER_MELEE_SPELL)
}
pub(super) fn player_melee_fighters(
    state: &State,
) -> Option<(crate::physical::Fighter, crate::physical::Fighter)> {
    let recipient = player_melee_recipient(state)?;
    let pet = state.pets.hostile();
    if !pet.admits(recipient) {
        return None;
    }
    Some(puppetmaster_feedback_actions::preview_pair(
        state,
        Target::Friendly(Recipient::Player),
        Target::Friendly(recipient),
        crate::puppetmaster_effects::AttackKind::Melee,
        crate::physical::player(state),
        fighter_with_effects(state, pet).ok()?,
    ))
}
pub(super) fn player_melee_reachable(state: &State) -> Option<bool> {
    player_melee_recipient(state).map(|r| {
        state.pets.hostile().admits(r)
            && reaches(
                state,
                state.player.position,
                state.pets.hostile().position(),
                2.5,
            )
    })
}
pub(super) fn player_checks(
    state: &mut State,
    round: crate::practice::Round,
    reachable: bool,
) -> Result<[bool; 2], String> {
    let Some((source, recipient)) = player_melee_fighters(state) else {
        if player_melee_recipient(state).is_some() {
            return Ok([false; 2]);
        }
        return Ok(crate::melee_skills::player_checks(state, round, reachable));
    };
    let mut hits = [true; 2];
    let Some(elapsed) = round.player_swing else {
        return Ok(hits);
    };
    if !reachable || elapsed != 14 && elapsed != 20 {
        return Ok(hits);
    }
    let source_target = Target::Friendly(Recipient::Player);
    let victim =
        Target::Friendly(player_melee_recipient(state).ok_or("Missing actual PET recipient")?);
    let (source, recipient) = puppetmaster_feedback_actions::modify_pair(
        state,
        source_target,
        victim,
        crate::puppetmaster_effects::AttackKind::Melee,
        source,
        recipient,
    )?;
    let chance = crate::melee_skills::hit_rate(
        source.accuracy,
        recipient.evasion,
        source.level,
        recipient.level,
    );
    hits[usize::from(elapsed == 20)] =
        puppetmaster_damage_actions::roll_accuracy(state, source_target, victim, chance);
    if !hits[usize::from(elapsed == 20)] {
        puppetmaster_feedback_actions::record_hit(
            state,
            source_target,
            victim,
            crate::puppetmaster_feedback::HitOutcome::Miss,
        )?;
    }
    Ok(hits)
}
pub(super) fn reconcile_player_receipt(state: &mut State) {
    let Some(recipient) = player_melee_recipient(state) else {
        return;
    };
    if !state.pets.hostile().admits(recipient) {
        if let Some(round) = state.practice.as_mut() {
            round.player_swing = None;
        }
        state.pets.clear_cast(PLAYER_MELEE);
        return;
    }
    if let Some(elapsed) = state.practice.and_then(|r| r.player_swing) {
        state
            .pets
            .advance_cast(PLAYER_MELEE, PLAYER_MELEE_SPELL, elapsed);
    } else {
        state.pets.clear_cast(PLAYER_MELEE);
    }
}

fn owner_job_valid(state: &State) -> bool {
    let pet = state.pets.player();
    let Some(kind) = pet.kind() else {
        return true;
    };
    if kind == Kind::Jug {
        if state.career.main() != Some(crate::jobs::Job::Beastmaster) {
            return false;
        }
        if let Some(jug) = state.beastmaster.jug() {
            if pet.level() > jug.cap(state.career, state.beastmaster_rewards.merits()) {
                return false;
            }
        }
    }
    if kind == Kind::Wyvern && state.career.main() != Some(crate::jobs::Job::Dragoon) {
        return false;
    }
    let job = kind.job();
    let main = if state.career.main() == Some(job) {
        crate::melee_skills::career_level(state.career)
    } else {
        0
    };
    let support = crate::job_content::rules_for(state.career)
        .ok()
        .and_then(|rules| state.career.support_level_for_selected(rules).ok())
        .flatten()
        .filter(|(j, _)| *j == job)
        .map_or(0, |(_, n)| n);
    main.max(support) > 0 && (kind == Kind::Charmed || pet.level() <= main.max(support))
}

pub(super) fn friendly_recipients(state: &State) -> Vec<Recipient> {
    let mut eligible = Vec::new();
    if state.health.hp > 0 {
        eligible.push(Recipient::Player);
    }
    for m in state.career.party().members() {
        let a = state.party_battle.actor(m);
        if state.career.party().is_active(m) && a.hp > 0 && a.placed {
            eligible.push(Recipient::Companion(m));
        }
    }
    if state.pets.player().placed() {
        if let Some(r) = state.pets.player().recipient() {
            eligible.push(r);
        }
    }
    eligible
}

/// Capture a native NPC spell's independently selected pet recipient. The old
/// seven-friendly target byte remains zero only inside its original producer.
pub(super) fn bind_native_cast(
    state: &mut State,
    caster: u32,
    spell: u16,
    pet: Option<crate::pets::State>,
) -> bool {
    let Some(pet) = pet else {
        return true;
    };
    if state
        .pets
        .bind_cast(caster, spell, 0, pet.recipient().expect("living candidate"))
        .is_err()
    {
        cancel_enemy_cast(state, caster);
        false
    } else {
        true
    }
}
pub(super) fn field_magic_event(
    state: &mut State,
    event: crate::field_magic::Event,
    candidates: &[(u32, Option<crate::pets::State>)],
) -> bool {
    use crate::{field_magic::Event, spellbook::Spell};
    match event {
        Event::Cast(id, s, _) => {
            bind_native_cast(
                state,
                id,
                s as u16,
                candidates
                    .iter()
                    .find(|(i, _)| *i == id)
                    .and_then(|(_, p)| *p),
            );
            false
        }
        Event::Interrupted(id, _) => {
            state.pets.clear_cast(id);
            false
        }
        Event::Resolve(id, s, _) => {
            let bound = state.pets.cast_recipient(id, s as u16);
            state.pets.clear_cast(id);
            let Some(recipient) = bound else {
                return false;
            };
            let pet = state.pets.player();
            if !pet.admits(recipient)
                || !control_position(state, id)
                    .is_some_and(|p| reaches(state, p, pet.position(), 20.))
            {
                return true;
            }
            let Some(r) = state.round_for_actor(id).filter(|r| r.active()) else {
                return true;
            };
            let real_spell = if s == Spell::Poison {
                crate::spellbook::Spell::Poison
            } else {
                crate::spellbook::Spell::Blind
            };
            let threshold = (i16::from(crate::control_magic::resist_threshold(
                crate::melee_skills::foe_level(r),
                pet.level(),
            )) + super::bard_enfeebling_actions::threshold_bonus(
                state,
                Target::Friendly(recipient),
                real_spell,
            ))
            .clamp(0, 95) as u8;
            let divisor =
                crate::control_magic::resist_divisor(state.tactical.skills.percentile(), threshold);
            if divisor > 0 {
                state.pets.player_mut().apply_status(
                    if s == Spell::Poison {
                        Status::Poison
                    } else {
                        Status::Blind
                    },
                    crate::field_magic::DURATION / u16::from(divisor),
                    if s == Spell::Poison { 1 } else { 0 },
                );
            }
            true
        }
        _ => false,
    }
}
pub(super) fn maat_magic_event(
    state: &mut State,
    event: crate::maat::Event,
    candidate: Option<crate::pets::State>,
) -> Result<bool, String> {
    use crate::{maat::Event, spellbook::Spell};
    let Some(job) = state.maat.job() else {
        return Ok(false);
    };
    let actor = crate::limit_break::stars::maat_actor(job);
    match event {
        Event::Cast(s) if !s.support() && s != Spell::CureIV => {
            bind_native_cast(state, actor, s as u16, candidate);
            Ok(false)
        }
        Event::Interrupted(_) => {
            state.pets.clear_cast(actor);
            Ok(false)
        }
        Event::Impact(s) => {
            let bound = state.pets.cast_recipient(actor, s as u16);
            state.pets.clear_cast(actor);
            let Some(recipient) = bound else {
                return Ok(false);
            };
            let pet = state.pets.player();
            if !pet.admits(recipient)
                || !control_position(state, actor)
                    .is_some_and(|p| reaches(state, p, pet.position(), 20.))
            {
                return Ok(true);
            }
            if s == Spell::Aspir {
                let requested = crate::control_magic::entry(s).potency.min(pet.mp());
                let drained = state.maat.absorb_mp(requested);
                state.pets.player_mut().spend_mp(drained);
            } else if matches!(s, Spell::Sleep | Spell::SleepII | Spell::Repose) {
                apply_sleep(state, recipient, s, crate::control_magic::duration(s), 0);
            } else {
                let amount = if s == Spell::Drain {
                    crate::control_magic::entry(s).potency
                } else {
                    crate::campaign_magic::entry(s).potency
                };
                let actual = beastmaster_actions::hurt_player_pet_from_v2(
                    state,
                    amount,
                    true,
                    Some(Target::Enemy(actor)),
                    s as u16,
                    AttackKind::Spell,
                    false,
                    crate::puppetmaster_damage_catalog::spell(s),
                    crate::puppetmaster_damage::PacketRole::Primary,
                )?;
                pet_hate!(state).enmity_hurt(actor, actual);
                if actual > 0 {
                    state.pets.player_mut().grant_tp(100);
                    record_dark_enemy_tp(state, actor, 100);
                }
                if s == Spell::Drain {
                    if let Some(r) = state
                        .practice
                        .as_mut()
                        .filter(|r| r.opponent.npc_id() == actor && r.active())
                    {
                        r.enemy_hp = r
                            .enemy_hp
                            .saturating_add(actual)
                            .min(crate::limit_break::stars::trial(job).hp);
                    }
                }
                state.battle.push(
                    state.clock.ticks(),
                    crate::battle::Kind::PetHit {
                        pet: recipient,
                        target: Target::Enemy(actor),
                        amount: actual,
                        outgoing: false,
                    },
                );
            }
            Ok(true)
        }
        _ => Ok(false),
    }
}

pub(super) fn hostile_bash_blocker(state: &State) -> Option<&'static str> {
    let Some((owner, generation)) = state.selected_hostile_pet else {
        return Some("Select a hostile pet");
    };
    state
        .hostile_pet_selection_blocker(owner, generation)
        .or_else(|| {
            (!reaches(
                state,
                state.player.position,
                state.pets.hostile().position(),
                2.5,
            ))
            .then_some("Approach the pet within Bash reach and sight")
        })
}
pub(super) fn apply_hostile_bash(state: &mut State, damage: u16, stun: u16) -> Result<(), String> {
    if hostile_bash_blocker(state).is_some() {
        return Err("Bash recipient changed before its staged impact".into());
    }
    let (owner, generation) = state.selected_hostile_pet.expect("checked selection");
    let recipient = Recipient::HostilePet { owner, generation };
    let damage = (u32::from(damage) * u32::from(state.pets.hostile().incoming_physical_percent())
        / 100)
        .min(u32::from(u16::MAX)) as u16;
    let damage = puppetmaster_actions::incoming_damage(state, state.pets.hostile(), damage, false);
    let actual = apply_pet_damage(
        state,
        state.pets.hostile(),
        crate::puppetmaster_effects::Incoming {
            attack: AttackKind::Special,
            event: state.clock.ticks().saturating_add(1),
            source: Some(Target::Friendly(Recipient::Player)),
            action: 500,
            kind: crate::puppetmaster_effects::DamageKind::Physical,
            amount: damage,
            area: false,
            retaliation: false,
        },
    )?;
    pet_defense::physical_bind_break(state, recipient, actual);
    if state.pets.hostile().alive() {
        state.pets.hostile_mut().apply_status(Status::Stun, stun, 0);
        let hate = pet_defense::physical_damage_hate(state, actual);
        state.pets.hostile_mut().enmity_recipient(
            Recipient::Player,
            1u16.saturating_add(hate.saturating_mul(2)),
            hate.saturating_mul(6),
        )?;
        if actual > 0 {
            state.pets.hostile_mut().grant_tp(100);
        }
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::PetHit {
            pet: recipient,
            target: Target::Friendly(Recipient::Player),
            amount: actual,
            outgoing: false,
        },
    );
    settle_lifecycle(state)
}

/// Same-scene trusted transports retain the actual character-owned pet pools,
/// while releasing source leases and canceling paid world-bound channels.
pub(super) fn local_arrival(state: &mut State) -> Result<(), String> {
    if state.pets.player().kind() == Some(Kind::Charmed) {
        release_player_with(state, false)?;
    }
    let casters: Vec<_> = state.pets.cast_bindings().map(|b| b.caster).collect();
    for caster in casters {
        cancel_enemy_cast(state, caster);
    }
    settle_lifecycle(state)?;
    if let Some(pet) = state.pets.hostile().lease() {
        state.maat.defeat_beastmaster_pet(pet.generation);
        state.maat.defeat_dragoon_pet(pet.generation);
        state.maat.defeat_summoner_pet(pet.generation);
        state.pets.hostile_mut().retire();
    }
    // Field.arrive's cross-scene policy discards NPC state. A local arena
    // transport keeps this retired slot's generation and paid clocks so the
    // next attempt cannot reuse an old recipient identity in the same scene.
    let retired_hostile = state.pets.hostile();
    state.puppetmaster_gear_effects.arrive();
    state.pets.arrive_local();
    *state.pets.hostile_mut() = retired_hostile;
    state.beastmaster.arrive();
    state.dragoon.arrive();
    state.pet_effects.arrive(state.pets);
    pet_offense::reconcile(state);
    beastmaster_actions::reconcile(state);
    Ok(())
}

/// Admit the actual native encounter with the actual claimant. A pet command
/// never grants master autoattack, damage, or master ENV membership.
pub(super) fn claim_enemy(state: &mut State, enemy: u32, master: bool) -> Result<(), String> {
    if state.encounter_target_blocker(enemy).is_some() {
        return Err("Native claim lost its actual available hostile source".into());
    }
    if !state.round_for_actor(enemy).is_some_and(|r| r.active()) {
        start_encounter_state(state, crate::practice::Opponent::Area(enemy))?;
    }
    if master {
        enmity_action(state, enemy, 0);
    } else {
        pet_hate!(state).enmity_claim(enemy, 1, 0)?;
    }
    Ok(())
}
