//! Actual independent-trial exceptional effects. The controller/PET channel owns
//! payment and one-shot impact admission; these adapters never grant resources.
use super::*;
use super::{
    puppetmaster_actions as automaton, puppetmaster_feedback_actions as feedback,
    puppetmaster_trial_runtime_actions as runtime,
};
use crate::{
    pets::{Kind, Owner, Recipient, Status, Target},
    puppetmaster_damage::{DamageFlavor, IncomingV2, PacketRole},
    puppetmaster_effects::{AttackKind, DamageKind},
    puppetmaster_feedback::{DamageOutcome, Key},
    puppetmaster_trial::boss::{Action, ActionSource, PaidAction},
    puppetmaster_trial_runtime as policy,
    skillchains::Element,
    spellbook::Spell,
};

fn exact_valkeng(s: &State, recipient: Recipient, living: bool) -> bool {
    let Some(attempt) = s.puppetmaster_trial.progress.attempt() else {
        return false;
    };
    let Recipient::HostilePet { owner, generation } = recipient else {
        return false;
    };
    let p = s.pets.hostile();
    owner == attempt.owner
        && s.puppetmaster_trial.boss.valkeng_generation() == Some(generation)
        && s.puppetmaster_trial_effects.attempt() == Some(attempt)
        && s.puppetmaster_trial_effects.valkeng_generation() == Some(generation)
        && p.kind() == Some(Kind::Automaton)
        && p.level() == policy::OWNER_LEVEL
        && p.profile_reference()
            .is_some_and(|reference| reference.id == policy::VALKENG_PROFILE)
        && p.owner() == Some(Owner::Hostile(owner))
        && p.generation() == generation
        && p.scene() == attempt.scene
        && p.population() == attempt.population
        && (!living || p.alive() && p.placed() && !s.puppetmaster_trial.boss.valkeng_defeated())
}
fn current_player_target(s: &State, target: Target, key: Option<Key>) -> bool {
    let Some(key) = key else {
        return false;
    };
    if key.target != target || s.pfd_cell(key).is_none() {
        return false;
    }
    match target {
        Target::Friendly(Recipient::Player) => {
            s.health.hp > 0
                && s.puppetmaster_trial_effects.player_key() == Some(key)
                && dragoon_actions::targetable(s, Recipient::Player)
        }
        Target::Friendly(r @ Recipient::PlayerPet { .. }) => {
            s.pets.player().admits(r)
                && s.pets.player().placed()
                && s.pets.player().scene() == s.pets.hostile().scene()
                && s.pets.player().population() == s.pets.hostile().population()
                && dragoon_actions::targetable(s, r)
        }
        _ => false,
    }
}
fn apply_stun(s: &mut State, target: Target, key: Key, duration: u16) -> Result<bool, String> {
    if duration == 0 || !current_player_target(s, target, Some(key)) {
        return Ok(false);
    }
    match target {
        Target::Friendly(Recipient::Player) => {
            if s.summoner_wards.status_guard(0) || s.paladin.status_resistance() == 100 {
                return Ok(false);
            }
            // A genuine first impact can precede the next global PCT tick.
            // Bind through its ordinary current-world reconciliation, using the
            // existing adopted policy and actual PFD lifetime, never raw padding.
            let (scene, population) = pet_actions::scene(s);
            if s.puppetmaster_feedback.scene != scene
                || s.puppetmaster_feedback.population != population
            {
                return Err("PUP Stun lacks the actual current PFD world binding".into());
            }
            puppetmaster_circuits_actions::reconcile(s)?;
            s.pct_update(key, |cell| {
                cell.stun_remaining = cell.stun_remaining.max(duration);
                Ok(())
            })?;
            puppetmaster_circuits_shared::interrupt_stunned(s, Recipient::Player);
            Ok(true)
        }
        Target::Friendly(r @ Recipient::PlayerPet { .. }) if s.pets.player().admits(r) => {
            Ok(s.pets.player_mut().apply_status(Status::Stun, duration, 0))
        }
        _ => Ok(false),
    }
}
fn resist_divisor(s: &State, spell: Spell, target: Target) -> u16 {
    let Some(level) = feedback::target_level(s, target) else {
        return 0;
    };
    // All intended opponents here are the actual Player or its generation-bound
    // PET. The same threshold-sign adapter is shared by existing PUP spell casts.
    u16::from(crate::campaign_magic::resistance_divisor_with_adjustment(
        s.clock.ticks(),
        spell,
        0,
        s.pets.hostile().level(),
        level,
        feedback::target_threshold_adjustment(s, target, spell),
    ))
}
/// Only the source adapter calls this after Boss.tick emitted the paid receipt
/// and the matching actual PET.take_ready_action was consumed exactly once.
pub(super) fn impact_exception(s: &mut State, paid: PaidAction) -> Result<(), String> {
    paid.validate()?;
    if !runtime::running(s)
        || paid.remaining != 0
        || Some(paid.attempt) != s.puppetmaster_trial.progress.attempt()
        || s.health.hp == 0
    {
        return Ok(());
    }
    let ActionSource::Valkeng { generation } = paid.source else {
        return Err("PUP exceptional impact requires an actual Valkeng source".into());
    };
    let recipient = Recipient::HostilePet {
        owner: paid.attempt.owner,
        generation,
    };
    let p = s.pets.hostile();
    if !exact_valkeng(s, recipient, true)
        || super::bard_sleep_actions::pet_blocked(s, p)
        || p.remaining(Status::Silence) > 0
        || p.pending().is_some()
    {
        return Ok(());
    }
    match paid.action {
        Action::ExceptionalShockSpikes => {
            if paid.target == Target::Friendly(recipient) && paid.target_key.is_none() {
                s.puppetmaster_trial_effects.apply_spikes(generation);
            }
        }
        Action::ExceptionalStun | Action::ExceptionalEnfeeble(_) => {
            if !current_player_target(s, paid.target, paid.target_key)
                || !automaton::within(s, p, paid.target, 20.)
            {
                return Ok(());
            }
            let spell = paid.action.spell().ok_or("PUP exceptional spell absent")?;
            let divisor = resist_divisor(s, spell, paid.target);
            if divisor == 0 {
                return Ok(());
            }
            let key = paid
                .target_key
                .ok_or("PUP exceptional target lifetime absent")?;
            if paid.action == Action::ExceptionalStun {
                apply_stun(s, paid.target, key, policy::STUN_DURATION / divisor)?;
            } else if paid.target == Target::Friendly(Recipient::Player) {
                s.puppetmaster_trial_effects
                    .apply_player_elemental(key, spell, divisor);
            } else if let Target::Friendly(r @ Recipient::PlayerPet { .. }) = paid.target {
                let target = s.pets.player();
                if target.admits(r) {
                    s.pet_effects.apply_elemental(target, spell, divisor);
                }
            }
        }
        _ => {
            return Err(
                "Owner/PUP ordinary action cannot use the exceptional effects adapter".into(),
            );
        }
    }
    Ok(())
}
/// Called once by the ordinary simulation step. Terminal-inside keeps its exact
/// attempt binding but removes all active effects; departure clears the record.
pub(super) fn tick_player_effects(s: &mut State) -> Result<(), String> {
    if !runtime::active(s) {
        return Ok(());
    }
    if !runtime::running(s) || s.health.hp == 0 {
        s.puppetmaster_trial_effects.clear_effects();
        return runtime::finish_outcome(s);
    }
    // Preparation has no Valkeng or bound PTE until the real owner encounter
    // admission. It must remain an ordinary ticking preparation phase.
    if !s.puppetmaster_trial_effects.used()
        && s.puppetmaster_trial.boss.valkeng_generation().is_none()
    {
        return Ok(());
    }
    if s.puppetmaster_trial_effects.attempt() != s.puppetmaster_trial.progress.attempt()
        || s.puppetmaster_trial_effects
            .player_key()
            .is_none_or(|key| s.pfd_cell(key).is_none())
    {
        return Err("PUP periodic effects lost their actual Player attempt/lifetime".into());
    }
    let valkeng_generation = (s.pets.hostile().alive()
        && !s.puppetmaster_trial.boss.valkeng_defeated())
    .then_some(s.pets.hostile().generation());
    s.puppetmaster_trial_effects.reconcile(
        s.puppetmaster_trial.progress.attempt(),
        s.puppetmaster_trial_effects.player_key(),
        valkeng_generation,
        true,
    );
    let requested = s.puppetmaster_trial_effects.tick();
    if requested > 0 {
        let actual = hurt_player(s, requested);
        sync_player_hp(s);
        if actual > 0 {
            if let (Some(attempt), Some(generation)) = (
                s.puppetmaster_trial_effects.attempt(),
                s.puppetmaster_trial_effects.valkeng_generation(),
            ) {
                s.battle.push(
                    s.clock.ticks(),
                    crate::battle::Kind::PetHit {
                        pet: Recipient::HostilePet {
                            owner: attempt.owner,
                            generation,
                        },
                        target: Target::Friendly(Recipient::Player),
                        amount: actual,
                        outgoing: true,
                    },
                );
            }
        }
        runtime::finish_outcome(s)?;
    }
    Ok(())
}
/// A lethal contact still suppresses this exact generation's legacy Fire; the
/// separate retaliation adapter requires a surviving living Valkeng.
pub(super) fn blocks_legacy_spikes(s: &State, recipient: Recipient) -> bool {
    runtime::active(s)
        && exact_valkeng(s, recipient, false)
        && matches!(recipient, Recipient::HostilePet { generation, .. }
            if s.puppetmaster_trial_effects.spikes(generation).is_some())
}
/// Retaliates against the actual admitted attacker, never the owner's native
/// round. Its typed packet is additional magic, cannot recurse, grants no TP and
/// cannot train Analyzer as a Special. Saved Stun RNG advances only after damage.
pub(super) fn retaliate_spikes(
    s: &mut State,
    recipient: Recipient,
    incoming: IncomingV2,
    outcome: DamageOutcome,
) -> Result<(), String> {
    if !runtime::running(s)
        || !blocks_legacy_spikes(s, recipient)
        || !exact_valkeng(s, recipient, true)
        || outcome.actual == 0
        || outcome.intercepted
        || incoming.base.kind != DamageKind::Physical
        || incoming.base.attack != AttackKind::Melee
        || incoming.base.retaliation
    {
        return Ok(());
    }
    let Some(target @ Target::Friendly(Recipient::Player | Recipient::PlayerPet { .. })) =
        incoming.base.source
    else {
        return Ok(());
    };
    let key = s.pfd_key(target);
    if !current_player_target(s, target, key) {
        return Ok(());
    }
    let generation = s.pets.hostile().generation();
    let spikes = s
        .puppetmaster_trial_effects
        .spikes(generation)
        .ok_or("PUP Lightning spikes disappeared")?;
    let source = Target::Friendly(recipient);
    let mut amount = puppetmaster_damage_actions::elemental_additional_amount(
        s,
        source,
        target,
        Element::Lightning,
        spikes.power,
    );
    if target == Target::Friendly(Recipient::Player) {
        amount = complete_spells::elemental_damage_after_accuracy(s, 0, Spell::Thunder, amount);
    }
    if amount == 0 {
        return Ok(());
    }
    let damage = feedback::packet_v2(
        s,
        source,
        target,
        amount,
        true,
        Action::ExceptionalShockSpikes.action_id(),
        AttackKind::Unknown,
        true,
        false,
        DamageFlavor::Magical(Some(Element::Lightning)),
        PacketRole::Retaliation,
    )?;
    if damage.actual > 0 {
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::PetHit {
                pet: recipient,
                target,
                amount: damage.actual,
                outgoing: true,
            },
        );
        if s.puppetmaster_trial_runtime.roll_spikes_stun() {
            // The successful Lightning packet may have defeated its attacker;
            // a dead/replaced recipient still consumes the eligible saved draw.
            if let Some(key) = key {
                apply_stun(s, target, key, policy::STUN_DURATION)?;
            }
        }
        runtime::finish_outcome(s)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn paid_impact(h: &mut Authority, action: Action) {
        // Explicit adapter fixture: real domain payment, real PET debit and
        // real PET windup, followed by the matching one-shot impact receipt.
        let context = runtime::context(&h.state);
        let paid = h
            .state
            .puppetmaster_trial
            .boss
            .begin(context, action)
            .unwrap()
            .unwrap();
        let before_mp = h.state.pets.hostile().mp();
        assert!(h.state.pets.hostile_mut().begin_action(
            paid.action.action_id(),
            paid.target,
            paid.windup,
            paid.recovery,
            paid.paid_mp,
            paid.paid_tp,
        ));
        assert_eq!(before_mp - h.state.pets.hostile().mp(), paid.paid_mp);
        let mut delivered = None;
        for _ in 0..paid.windup {
            h.state.pets.hostile_mut().tick();
            let context = runtime::context(&h.state);
            for receipt in h
                .state
                .puppetmaster_trial
                .boss
                .tick(context)
                .into_iter()
                .flatten()
            {
                if receipt.action == action {
                    delivered = Some(receipt);
                }
            }
        }
        let actual = h.state.pets.hostile_mut().take_ready_action().unwrap();
        let receipt = delivered.unwrap();
        assert_eq!(
            (
                actual.action,
                actual.generation,
                actual.target,
                actual.paid_mp
            ),
            (
                receipt.action.action_id(),
                h.state.pets.hostile().generation(),
                receipt.target,
                receipt.paid_mp
            )
        );
        impact_exception(&mut h.state, receipt).unwrap();
    }
    fn player_pet(h: &mut Authority) -> Recipient {
        // A generation-bound player automaton is an explicit recipient fixture;
        // no unlock, equipment or free acquisition is claimed by this setup.
        let attempt = h.state.puppetmaster_trial.progress.attempt().unwrap();
        let mut admission = crate::pets::Admission::called(
            Owner::Player,
            policy::VALKENG_PROFILE,
            66,
            attempt.scene,
            attempt.population,
        )
        .unwrap();
        admission.position = h.state.player.position + Vec3::X;
        admission.placed = true;
        assert!(h.state.pets.player_mut().admit(admission).unwrap());
        let recipient = h.state.pets.player().recipient().unwrap();
        feedback::key(&mut h.state, Target::Friendly(recipient))
            .unwrap()
            .unwrap();
        recipient
    }
    fn ensure_lightning_damage(s: &mut State, source: Recipient, target: Target) {
        for _ in 0..1000 {
            if puppetmaster_damage_actions::elemental_additional_amount(
                s,
                Target::Friendly(source),
                target,
                Element::Lightning,
                12,
            ) > 0
            {
                return;
            }
            s.clock.tick();
        }
        panic!("fixture never found a nonzero real Lightning resistance tier");
    }
    fn ensure_exception_hit(s: &mut State, spell: Spell, target: Target) {
        for _ in 0..1000 {
            if resist_divisor(s, spell, target) > 0 {
                return;
            }
            s.clock.tick();
        }
        panic!("fixture never found an admitted exceptional resistance tier");
    }
    fn incoming(s: &State, source: Target) -> IncomingV2 {
        IncomingV2 {
            base: crate::puppetmaster_effects::Incoming {
                source: Some(source),
                action: 97,
                attack: AttackKind::Melee,
                event: s.clock.ticks().saturating_add(1),
                kind: DamageKind::Physical,
                amount: 10,
                area: false,
                retaliation: false,
            },
            flavor: DamageFlavor::Physical(crate::puppetmaster_damage::PhysicalForm::HandToHand),
            role: PacketRole::Primary,
        }
    }
    #[test]
    fn puppetmaster_trial_runtime_effects_real_paid_spikes_impact_and_generation() {
        let mut h = runtime::fixture();
        let generation = h.state.pets.hostile().generation();
        assert_eq!(h.state.puppetmaster_trial_effects.spikes(generation), None);
        paid_impact(&mut h, Action::ExceptionalShockSpikes);
        let spikes = h
            .state
            .puppetmaster_trial_effects
            .spikes(generation)
            .unwrap();
        assert_eq!((spikes.remaining, spikes.power), (18000, 12));
        let recipient = h.state.pets.hostile().recipient().unwrap();
        assert!(blocks_legacy_spikes(&h.state, recipient));
        assert!(!blocks_legacy_spikes(
            &h.state,
            Recipient::HostilePet {
                owner: crate::puppetmaster_trial::MENTOR_ACTOR,
                generation: generation + 1
            }
        ));
        assert!(!blocks_legacy_spikes(&h.state, Recipient::Player));
    }
    #[test]
    fn puppetmaster_trial_runtime_effects_actual_player_contact_hurts_attacker_not_owner_and_draws_once(
    ) {
        let mut h = runtime::fixture();
        paid_impact(&mut h, Action::ExceptionalShockSpikes);
        let pet = h.state.pets.hostile();
        let recipient = pet.recipient().unwrap();
        ensure_lightning_damage(&mut h.state, recipient, Target::Friendly(Recipient::Player));
        let owner_before = h.state.practice.unwrap().enemy_hp;
        let player_before = h.state.health.hp;
        let mut expected_rng = h.state.puppetmaster_trial_runtime;
        let stun = expected_rng.roll_spikes_stun();
        let hit = incoming(&h.state, Target::Friendly(Recipient::Player));
        let outcome = pet_actions::apply_pet_damage_outcome_v2(&mut h.state, pet, hit).unwrap();
        assert_eq!(outcome.actual, 10);
        assert_eq!(h.state.pets.hostile().hp(), pet.hp() - 10);
        assert!(
            h.state.health.hp < player_before,
            "real Lightning damages the actual master attacker"
        );
        assert_eq!(
            h.state.practice.unwrap().enemy_hp,
            owner_before,
            "mentor never substitutes for the damaged PET"
        );
        assert_eq!(h.state.puppetmaster_trial_runtime, expected_rng);
        let key = h.state.puppetmaster_trial_effects.player_key().unwrap();
        assert_eq!(
            h.state.puppetmaster_circuits.stun(key),
            if stun { 120 } else { 0 }
        );
    }
    #[test]
    fn puppetmaster_trial_runtime_effects_actual_pet_contact_hurts_its_generation_only() {
        let mut h = runtime::fixture();
        let attacker = player_pet(&mut h);
        paid_impact(&mut h, Action::ExceptionalShockSpikes);
        let valkeng = h.state.pets.hostile();
        ensure_lightning_damage(
            &mut h.state,
            valkeng.recipient().unwrap(),
            Target::Friendly(attacker),
        );
        let pet_hp = h.state.pets.player().hp();
        let hero_hp = h.state.health.hp;
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        let mut expected_rng = h.state.puppetmaster_trial_runtime;
        let stun = expected_rng.roll_spikes_stun();
        let packet = incoming(&h.state, Target::Friendly(attacker));
        let outcome =
            pet_actions::apply_pet_damage_outcome_v2(&mut h.state, valkeng, packet).unwrap();
        assert_eq!(outcome.actual, 10);
        assert!(h.state.pets.player().hp() < pet_hp);
        assert_eq!(h.state.health.hp, hero_hp);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        assert_eq!(h.state.puppetmaster_trial_runtime, expected_rng);
        assert_eq!(
            h.state.pets.player().remaining(Status::Stun),
            if stun { 120 } else { 0 }
        );
    }
    #[test]
    fn puppetmaster_trial_runtime_effects_paid_elementals_use_real_player_and_pet_fields() {
        let mut h = runtime::fixture();
        ensure_exception_hit(
            &mut h.state,
            Spell::Burn,
            Target::Friendly(Recipient::Player),
        );
        paid_impact(&mut h, Action::ExceptionalEnfeeble(Spell::Burn));
        assert!(h.state.puppetmaster_trial_effects.has(Spell::Burn));
        let mut h = runtime::fixture();
        let pet = player_pet(&mut h);
        h.state
            .pets
            .hostile_mut()
            .set_target(Some(Target::Friendly(pet)));
        ensure_exception_hit(&mut h.state, Spell::Frost, Target::Friendly(pet));
        paid_impact(&mut h, Action::ExceptionalEnfeeble(Spell::Frost));
        assert!(
            h.state
                .pet_effects
                .elemental_remaining(h.state.pets.player(), Spell::Frost)
                > 0
        );
        assert!(!h.state.puppetmaster_trial_effects.has(Spell::Frost));
        let key = h
            .state
            .puppetmaster_feedback
            .key(Target::Friendly(pet))
            .unwrap();
        assert!(h
            .state
            .pets
            .player_mut()
            .begin_action(1, Target::Friendly(pet), 20, 20, 0, 0));
        assert!(apply_stun(&mut h.state, Target::Friendly(pet), key, 120).unwrap());
        assert_eq!(h.state.pets.player().pending(), None);
        assert_eq!(h.state.pets.player().remaining(Status::Stun), 120);
    }
    #[test]
    fn puppetmaster_trial_runtime_effects_absorbed_lightning_and_lethal_valkeng_do_not_draw() {
        let mut h = runtime::fixture();
        let attacker = player_pet(&mut h);
        paid_impact(&mut h, Action::ExceptionalShockSpikes);
        assert!(h
            .state
            .pets
            .player_mut()
            .apply_benefit(crate::pets::Benefit {
                spell: Some(Spell::Stoneskin),
                remaining: 18000,
                pool: 350,
            }));
        let valkeng = h.state.pets.hostile();
        ensure_lightning_damage(
            &mut h.state,
            valkeng.recipient().unwrap(),
            Target::Friendly(attacker),
        );
        let before_rng = h.state.puppetmaster_trial_runtime;
        let hp = h.state.pets.player().hp();
        let packet = incoming(&h.state, Target::Friendly(attacker));
        assert_eq!(
            pet_actions::apply_pet_damage_outcome_v2(&mut h.state, valkeng, packet)
                .unwrap()
                .actual,
            10
        );
        assert_eq!(h.state.pets.player().hp(), hp);
        assert_eq!(h.state.puppetmaster_trial_runtime, before_rng);
        assert!(h.state.pets.player().benefit(Spell::Stoneskin).pool < 350);
        let mut h = runtime::fixture();
        paid_impact(&mut h, Action::ExceptionalShockSpikes);
        let valkeng = h.state.pets.hostile();
        let mut packet = incoming(&h.state, Target::Friendly(Recipient::Player));
        packet.base.amount = u16::MAX;
        let before_rng = h.state.puppetmaster_trial_runtime;
        let hp = h.state.health.hp;
        assert!(
            pet_actions::apply_pet_damage_outcome_v2(&mut h.state, valkeng, packet)
                .unwrap()
                .actual
                > 0
        );
        assert!(!h.state.pets.hostile().alive());
        assert_eq!(h.state.health.hp, hp);
        assert_eq!(h.state.puppetmaster_trial_runtime, before_rng);
    }
    #[test]
    fn puppetmaster_trial_runtime_effects_rejected_contacts_do_not_spend_saved_proc_rng() {
        let mut h = runtime::fixture();
        paid_impact(&mut h, Action::ExceptionalShockSpikes);
        let recipient = h.state.pets.hostile().recipient().unwrap();
        let base = incoming(&h.state, Target::Friendly(Recipient::Player));
        let original = h.state.clone();
        for case in 0..8 {
            h.state = original.clone();
            let mut hit = base;
            let mut outcome = DamageOutcome {
                actual: 10,
                intercepted: false,
                absorbed: 0,
            };
            match case {
                0 => outcome.actual = 0,
                1 => outcome.intercepted = true,
                2 => hit.base.attack = AttackKind::Ranged,
                3 => hit.base.attack = AttackKind::Spell,
                4 => hit.base.kind = DamageKind::Magical,
                5 => hit.base.retaliation = true,
                6 => hit.base.source = Some(Target::Enemy(crate::puppetmaster_trial::MENTOR_ACTOR)),
                7 => {
                    hit.base.source = Some(Target::Friendly(Recipient::PlayerPet {
                        generation: u32::MAX,
                    }))
                }
                _ => unreachable!(),
            }
            retaliate_spikes(&mut h.state, recipient, hit, outcome).unwrap();
            assert_eq!(
                h.state.puppetmaster_trial_runtime, original.puppetmaster_trial_runtime,
                "case {case}"
            );
            assert_eq!(h.state.health, original.health, "case {case}");
            assert_eq!(h.state.pets, original.pets, "case {case}");
        }
    }
    #[test]
    fn puppetmaster_trial_runtime_effects_periodic_player_hp_and_continue_phase() {
        let mut h = runtime::fixture();
        let key = h.state.puppetmaster_trial_effects.player_key().unwrap();
        assert!(h
            .state
            .puppetmaster_trial_effects
            .apply_player_elemental(key, Spell::Burn, 1));
        // Before the due pulse no HP event exists. Two codec restores retain
        // the actual phase rather than restarting its paid effect.
        for _ in 0..179 {
            tick_player_effects(&mut h.state).unwrap();
        }
        let saved = h.state.puppetmaster_trial_effects.encode().unwrap();
        h.state.puppetmaster_trial_effects =
            crate::puppetmaster_trial_effects::Field::decode(&saved).unwrap();
        let again = h.state.puppetmaster_trial_effects.encode().unwrap();
        h.state.puppetmaster_trial_effects =
            crate::puppetmaster_trial_effects::Field::decode(&again).unwrap();
        let hp = h.state.health.hp;
        // Solo PUP has no master MP and cannot ordinarily cast or rest during
        // its active encounter; do not fabricate either channel for this proof.
        let mp = h.state.magic.mana;
        assert_eq!(mp, 0);
        tick_player_effects(&mut h.state).unwrap();
        assert_eq!(h.state.health.hp, hp - 5);
        assert_eq!(h.state.practice.unwrap().player_hp, h.state.health.hp);
        assert_eq!(h.state.magic.casting, None);
        assert_eq!(
            h.state.magic.mana, mp,
            "periodic damage grants no master MP"
        );
        let hp = h.state.health.hp;
        tick_player_effects(&mut h.state).unwrap();
        assert_eq!(h.state.health.hp, hp, "one due pulse cannot replay");
    }
    #[test]
    fn puppetmaster_trial_runtime_effects_stun_interrupts_actual_player_channel() {
        let mut h = runtime::fixture();
        let target = Target::Friendly(Recipient::Player);
        let key = h.state.puppetmaster_trial_effects.player_key().unwrap();
        // Explicitly seeded carried item; this tests the real player channel,
        // not its supplier/acquisition or a fabricated master MP spell cast.
        let item = crate::inventory::Item::InstantWarp;
        if h.state.inventory.count(item) == 0 {
            assert!(h.state.inventory.add(item, 1));
        }
        h.state.item_use.adopt(h.state.career, true).unwrap();
        assert!(h.state.item_use.begin(h.state.inventory));
        assert!(h.state.item_use.busy());
        let carried = h.state.inventory.count(item);
        let mp = h.state.magic.mana;
        assert_eq!(mp, 0);
        assert!(apply_stun(&mut h.state, target, key, 120).unwrap());
        assert_eq!(h.state.puppetmaster_circuits.stun(key), 120);
        assert_eq!(
            h.state.puppetmaster_circuits.scene,
            h.state.puppetmaster_feedback.scene
        );
        assert_eq!(
            h.state.puppetmaster_circuits.population,
            h.state.puppetmaster_feedback.population
        );
        assert!(!h.state.item_use.busy());
        assert_eq!(
            h.state.inventory.count(item),
            carried,
            "cancellation never consumes an uncommitted transport item"
        );
        assert_eq!(h.state.magic.mana, mp);
    }
}
