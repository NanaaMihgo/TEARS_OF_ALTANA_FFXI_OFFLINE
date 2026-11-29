//! Actual independent PUP owner/PET combat. Ordinary invitation/transport is gated.
use super::*;
use crate::{
    pets::{Order, Owner, Pending, Recipient, Status, Target},
    practice::{Outcome, Round},
    puppetmaster_trial::{
        self as trial,
        boss::{self, Action, Context, PaidAction},
        progress::Phase,
    },
    puppetmaster_trial_runtime::{self as runtime, Validation},
};
pub(super) fn active(s: &State) -> bool {
    s.puppetmaster_trial_runtime_available
        && s.puppetmaster_trial_runtime.adopted()
        && s.puppetmaster_instance.binding().is_some_and(|b| {
            s.puppetmaster_trial.progress.inside()
                && s.puppetmaster_trial.progress.attempt() == Some(b.attempt)
                && b.attempt.owner == trial::MENTOR_ACTOR
                && s.area.as_ref().is_some_and(|a| {
                    a.binding().scene == b.attempt.scene && a.identity() == b.attempt.population
                })
                && b.attempt.population == crate::puppetmaster_trial_instance::derived_population()
        })
}
pub(super) fn running(s: &State) -> bool {
    active(s) && s.puppetmaster_trial.progress.running()
}
pub(super) fn is_owner(s: &State, id: u32) -> bool {
    active(s) && id == trial::MENTOR_ACTOR
}
pub(super) fn owner_hands(s: &State, id: u32) -> Option<u8> {
    is_owner(s, id).then_some(2)
}
/// Full pair interval. Parent subtracts the native30-tick attack pose for recovery.
pub(super) fn owner_cycle(s: &State, id: u32) -> Option<u16> {
    is_owner(s, id).then_some(runtime::OWNER_CYCLE)
}
pub(super) fn owner_tp(s: &State, id: u32) -> Option<u16> {
    is_owner(s, id).then(|| s.puppetmaster_trial.boss.owner_tp())
}
pub(super) fn credit_owner_tp(s: &mut State, id: u32, gain: u16) -> Option<u16> {
    if !is_owner(s, id) {
        return None;
    }
    Some(s.puppetmaster_trial.boss.credit_owner_tp(gain))
}
pub(super) fn drain_owner_tp(s: &mut State, id: u32, requested: u16) -> Option<u16> {
    if !is_owner(s, id) {
        return None;
    }
    Some(s.puppetmaster_trial.boss.drain_owner_tp(requested))
}
fn owner_target(s: &State) -> Target {
    pet_actions::defender(s, trial::MENTOR_ACTOR)
        .and_then(|p| p.recipient())
        .map_or(Target::Friendly(Recipient::Player), Target::Friendly)
}
fn target_key(s: &State, t: Target) -> Option<crate::puppetmaster_feedback::Key> {
    s.pfd_key(t)
}
fn in_range(s: &State, from: Vec3, target: Target, range: f32) -> bool {
    pet_actions::target_position(s, target)
        .is_some_and(|to| pet_actions::reaches(s, from, to, range))
}
pub(super) fn context(s: &State) -> Context {
    let owner = s.round_for_actor(trial::MENTOR_ACTOR);
    let p = s.pets.hostile();
    let target = owner_target(s);
    let owner_position = control_position(s, trial::MENTOR_ACTOR);
    let pet_target = p.target().unwrap_or(target);
    let target_stunned = match pet_target {
        Target::Friendly(Recipient::Player) => s.circuits_stunned(Recipient::Player),
        Target::Friendly(r) if s.pets.player().admits(r) => {
            s.pets.player().remaining(Status::Stun) > 0
        }
        _ => false,
    };
    let active_enfeebles = boss::ENFEEBLES
        .into_iter()
        .enumerate()
        .fold(0, |mask, (i, spell)| {
            let has = match pet_target {
                Target::Friendly(Recipient::Player) => s
                    .puppetmaster_trial_effects
                    .player_key()
                    .is_some_and(|_| s.puppetmaster_trial_effects.has(spell)),
                Target::Friendly(r) if s.pets.player().admits(r) => {
                    s.pet_effects.elemental_remaining(s.pets.player(), spell) > 0
                }
                _ => false,
            };
            if has {
                mask | (1 << i)
            } else {
                mask
            }
        });
    Context {
        attempt: s.puppetmaster_trial.progress.attempt(),
        running: running(s),
        engaged: s.puppetmaster_trial.progress.phase() == Phase::Engaged,
        player_alive: s.health.hp > 0,
        owner_alive: owner.is_some_and(|r| r.enemy_hp > 0),
        owner_blocked: s.native_asleep(trial::MENTOR_ACTOR)
            || s.mixed
                .control
                .stunned(&s.battle_group.controls, trial::MENTOR_ACTOR)
            || s.paladin.stunned(trial::MENTOR_ACTOR)
            || s.dark_knight.bash_stunned(trial::MENTOR_ACTOR)
            || s.samurai.bash_stunned(trial::MENTOR_ACTOR),
        owner_hp: owner.map_or(runtime::OWNER_HP, |r| r.enemy_hp),
        owner_max_hp: runtime::OWNER_HP,
        owner_in_range: owner_position.is_some_and(|pos| in_range(s, pos, target, 4.)),
        owner_target: Some(target),
        owner_key: target_key(s, target),
        pet_generation: p.present().then_some(p.generation()),
        pet_alive: p.alive(),
        pet_blocked: super::bard_sleep_actions::pet_blocked(s, p)
            || p.remaining(Status::Silence) > 0,
        pet_free: p.pending().is_none() && p.recovery() == 0,
        pet_mp: p.mp(),
        pet_hp: p.hp(),
        pet_max_hp: runtime::VALKENG_HP,
        pet_in_range: p.placed() && in_range(s, p.position(), pet_target, 20.),
        pet_target: Some(pet_target),
        pet_key: target_key(s, pet_target),
        target_stunned,
        spikes_active: s
            .puppetmaster_trial_effects
            .spikes(p.generation())
            .is_some(),
        active_enfeebles,
    }
}
fn spawn_position(s: &State, owner: Vec3) -> Result<Vec3, String> {
    let mut bodies = s.area.as_ref().map_or(Vec::new(), |a| {
        a.actors()
            .iter()
            .map(|a| crate::collision::BodyObstacle {
                feet: a.home,
                radius: a.radius,
                height: a.height,
            })
            .collect()
    });
    bodies.push(crate::collision::BodyObstacle {
        feet: s.player.position,
        radius: 0.3,
        height: 1.8,
    });
    let playerpet = s.pets.player();
    if playerpet.alive() && playerpet.placed() {
        bodies.push(crate::collision::BodyObstacle {
            feet: playerpet.position(),
            radius: 0.3,
            height: 1.8,
        });
    }
    runtime::valkeng_position(&s.collision, owner, &bodies)
}
pub(super) fn on_new_owner_round(s: &mut State, round: Round) -> Result<(), String> {
    if !is_owner(s, round.opponent.npc_id()) {
        return Ok(());
    }
    if s.puppetmaster_trial.progress.phase() != Phase::Preparing
        || !round.active()
        || round.enemy_hp != runtime::OWNER_HP
        || round.enemy_reference() != Some(runtime::owner_reference()?)
        || s.round_for_actor(trial::MENTOR_ACTOR) != Some(round)
        || s.puppetmaster_trial.boss.valkeng_generation().is_some()
        || s.pets.hostile().present()
    {
        return Err(
            "PUP actual engagement requires one fresh owner round and vacant PET slot".into(),
        );
    }
    let mut n = s.clone();
    let owner = control_position(&n, trial::MENTOR_ACTOR).ok_or("PUP mentor has no actual pose")?;
    let position = spawn_position(&n, owner)?;
    let (scene, population) = pet_actions::scene(&n);
    let mut admission = crate::pets::Admission::called(
        Owner::Hostile(trial::MENTOR_ACTOR),
        runtime::VALKENG_PROFILE,
        runtime::OWNER_LEVEL,
        scene,
        population,
    )?;
    admission.hp = runtime::VALKENG_HP;
    admission.mp = runtime::VALKENG_MP;
    admission.position = position;
    admission.placed = true;
    if !n.pets.hostile_mut().admit(admission)? || !n.puppetmaster_trial.progress.engage() {
        return Err("Actual PUP owner/PET engagement changed".into());
    }
    let generation = n.pets.hostile().generation();
    n.puppetmaster.hostile.bind(generation);
    if !n.puppetmaster_trial.boss.bind_valkeng(generation) {
        return Err("Valkeng generation already bound".into());
    }
    n.pets
        .hostile_mut()
        .set_target(Some(Target::Friendly(Recipient::Player)));
    n.pets.hostile_mut().set_order(Order::Attack);
    puppetmaster_feedback_actions::key(&mut n, Target::Enemy(trial::MENTOR_ACTOR))?
        .ok_or("Owner lacks actual PFD lifetime")?;
    let playerkey =
        puppetmaster_feedback_actions::key(&mut n, Target::Friendly(Recipient::Player))?
            .ok_or("Player lacks actual PFD lifetime")?;
    puppetmaster_feedback_actions::key(
        &mut n,
        Target::Friendly(Recipient::HostilePet {
            owner: trial::MENTOR_ACTOR,
            generation,
        }),
    )?
    .ok_or("Valkeng lacks actual PFD lifetime")?;
    if !n.puppetmaster_trial_effects.bind_attempt(
        n.puppetmaster_trial.progress.attempt().unwrap(),
        playerkey,
        generation,
    )? {
        return Err("PUP effects already bind another attempt".into());
    }
    *s = n;
    Ok(())
}
fn matching_pet_receipt(p: crate::pets::State, q: Pending, r: PaidAction) -> bool {
    r.action.pet_source()
        && q.action == r.action.action_id()
        && q.target == r.target
        && q.generation == p.generation()
        && q.scene == r.attempt.scene
        && q.windup == r.windup
        && q.remaining == 0
        && r.remaining == 0
        && q.paid_mp == r.paid_mp
        && q.paid_tp == 0
        && p.mp() <= r.mp_after
}
fn owner_weapon_skill(s: &mut State, r: PaidAction) -> Result<(), String> {
    let Action::OwnerWs(id) = r.action else {
        return Ok(());
    };
    let Some(round) = s
        .round_for_actor(trial::MENTOR_ACTOR)
        .filter(|r| r.active())
    else {
        return Ok(());
    };
    for hit in 0..crate::weapon_skills::definition(id).hits {
        if !running(s) || s.health.hp == 0 {
            break;
        }
        let defender = match r.target {
            Target::Friendly(Recipient::Player) => crate::physical::player(s),
            Target::Friendly(recipient)
                if s.pets.player().admits(recipient) && s.pets.player().alive() =>
            {
                pet_actions::fighter_with_effects(s, s.pets.player())?
            }
            _ => break,
        };
        let attacker = crate::physical::enemy(s, round);
        let (attacker, defender) = puppetmaster_feedback_actions::modify_pair(
            s,
            Target::Enemy(trial::MENTOR_ACTOR),
            r.target,
            crate::puppetmaster_effects::AttackKind::Special,
            attacker,
            defender,
        )?;
        let defense = if r.target == Target::Friendly(Recipient::Player) {
            crate::physical::special_defense(s, trial::MENTOR_ACTOR, None)
        } else {
            Default::default()
        };
        let outcome = crate::weapon_skills::resolve_hit(
            id,
            hit,
            r.paid_tp,
            attacker,
            defender,
            defense,
            &mut s.tactical.skills,
        );
        if !outcome.landed {
            continue;
        }
        let result = puppetmaster_feedback_actions::packet_v2(
            s,
            Target::Enemy(trial::MENTOR_ACTOR),
            r.target,
            outcome.defense.damage,
            false,
            r.action.action_id(),
            crate::puppetmaster_effects::AttackKind::Special,
            false,
            false,
            crate::puppetmaster_damage::DamageFlavor::Physical(
                crate::puppetmaster_damage::PhysicalForm::HandToHand,
            ),
            crate::puppetmaster_damage::PacketRole::Primary,
        )?;
        if result.actual > 0 {
            match r.target {
                Target::Friendly(Recipient::Player) => {
                    samurai_normal_tp(
                        (
                            &mut s.tactical,
                            s.corsair_roll
                                .strength(crate::corsair_rolls::Effect::StoreTp),
                        ),
                        s.samurai,
                        s.career,
                        false,
                        result.actual,
                        runtime::OWNER_CYCLE / 2,
                        0,
                    );
                    enmity_hurt(s, trial::MENTOR_ACTOR, 0, result.actual);
                }
                Target::Friendly(recipient) if s.pets.player().admits(recipient) => {
                    s.pets.player_mut().grant_tp(100);
                }
                _ => {}
            }
        }
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::Hit {
                opponent: round.opponent,
                outgoing: false,
                amount: result.actual,
                source: crate::battle::Source::WeaponSkill(id),
                braced: false,
            },
        );
    }
    Ok(())
}
pub(super) fn after_pet_clock(s: &mut State) -> Result<(), String> {
    if !active(s) {
        return Ok(());
    }
    finish_outcome(s)?;
    if !running(s) || s.puppetmaster_trial.progress.phase() != Phase::Engaged {
        return Ok(());
    }
    let mut n = s.clone();
    let target = owner_target(&n);
    puppetmaster_feedback_actions::key(&mut n, target)?;
    if let Some(target) = n.pets.hostile().target() {
        puppetmaster_feedback_actions::key(&mut n, target)?;
    }
    let c = context(&n);
    let ready = n.puppetmaster_trial.boss.tick(c);
    if let Some(receipt) = ready[1] {
        let p = n.pets.hostile();
        let pending = n
            .pets
            .hostile_mut()
            .take_ready_action()
            .ok_or("PUP Boss impact lacks ready paid PET action")?;
        if !matching_pet_receipt(p, pending, receipt) {
            return Err("PUP Boss/PET impact clocks or payment differ".into());
        }
        puppetmaster_trial_runtime_effects::impact_exception(&mut n, receipt)?;
    }
    if let Some(receipt) = ready[0] {
        match receipt.action {
            Action::OwnerWs(_) => owner_weapon_skill(&mut n, receipt)?,
            Action::Maneuver(element) => {
                n.puppetmaster.hostile.maneuver(usize::from(element), false);
            }
            Action::Overdrive => n.puppetmaster.hostile.overdrive = boss::OVERDRIVE_DURATION,
            _ => return Err("Owner receipt contains a PET action".into()),
        }
    }
    if n.puppetmaster_trial.boss.pet_pending().is_none()
        && n.pets
            .hostile()
            .pending()
            .is_some_and(|p| p.action >= boss::ACTION_BASE)
    {
        n.pets.hostile_mut().cancel_action();
    }
    let c = context(&n);
    if let Some(action) = n.puppetmaster_trial.boss.candidate(c) {
        let mut candidate = n.clone();
        if let Some(receipt) = candidate.puppetmaster_trial.boss.begin(c, action)? {
            if !action.pet_source()
                || candidate.pets.hostile_mut().begin_action(
                    action.action_id(),
                    receipt.target,
                    receipt.windup,
                    receipt.recovery,
                    receipt.paid_mp,
                    0,
                )
            {
                n = candidate;
            }
        }
    }
    finish_outcome(&mut n)?;
    *s = n;
    Ok(())
}
pub(super) fn finish_outcome(s: &mut State) -> Result<(), String> {
    if !active(s) {
        return Ok(());
    }
    let owner = s.round_for_actor(trial::MENTOR_ACTOR);
    if let Some(generation) = s.puppetmaster_trial.boss.valkeng_generation() {
        // Generic PET lifecycle may already have retired a living automaton
        // because its owner/player resolved. Only an ongoing real owner fight
        // can authenticate a separate Valkeng defeat from the retired body.
        if s.puppetmaster_trial.progress.running()
            && s.health.hp > 0
            && owner.is_some_and(|r| r.active() && r.enemy_hp > runtime::OWNER_HP / 4)
            && s.pets.hostile().generation() == generation
            && !s.pets.hostile().alive()
        {
            s.puppetmaster_trial.boss.observe_valkeng(generation, false);
        }
    }
    s.puppetmaster_trial
        .progress
        .observe(trial::progress::Outcome {
            player_alive: s.health.hp > 0,
            owner_hp: owner.map_or(runtime::OWNER_HP, |r| r.enemy_hp),
            owner_max_hp: runtime::OWNER_HP,
            valkeng_alive: s.pets.hostile().alive(),
        });
    if !s.puppetmaster_trial.progress.running() {
        s.puppetmaster_trial.boss.cancel();
        s.pets.hostile_mut().cancel_action();
        s.puppetmaster_trial_effects.clear_effects();
        if let Some(mut r) = owner {
            r.player_hp = s.health.hp;
            r.finish(if r.enemy_hp == 0 {
                Outcome::Won
            } else if s.health.hp == 0 {
                Outcome::Lost
            } else {
                Outcome::Stopped
            });
            store_control_round(s, r)?;
        }
        // Retire the actual body, retaining its monotonic PET generation and
        // PTE binding. Owner outcome alone is not recorded as Valkeng defeat.
        s.pets.hostile_mut().retire();
        puppetmaster_actions::reconcile(s);
        puppetmaster_effects_actions::reconcile(s);
        puppetmaster_triggers_actions::reconcile(s);
        puppetmaster_feedback_actions::reconcile(s)?;
        puppetmaster_circuits_actions::reconcile(s)?;
        puppetmaster_damage_actions::reconcile(s);
        puppetmaster_toolkit_actions::reconcile(s)?;
        s.pet_effects.reconcile(s.pets);
        s.selected_hostile_pet = None;
        s.auto_attack = None;
    }
    Ok(())
}
pub(super) fn tick_outcome(s: &mut State) -> Result<(), String> {
    if !active(s) {
        return Ok(());
    }
    s.puppetmaster_trial.progress.tick(s.health.hp > 0);
    finish_outcome(s)
}
pub(super) fn owns_checkpoint(cp: &Checkpoint, h: bool, p: Pending) -> bool {
    h && cp.puppetmaster_trial_runtime.adopted()
        && cp.puppetmaster_instance.active()
        && runtime::matches_exception(&cp.puppetmaster_trial, cp.pets.hostile(), p)
}
pub(super) fn validate_checkpoint(cp: &Checkpoint, scene: u64) -> Result<(), String> {
    runtime::validate_records(Validation {
        trial: &cp.puppetmaster_trial,
        instance: cp.puppetmaster_instance,
        effects: cp.puppetmaster_trial_effects,
        runtime: cp.puppetmaster_trial_runtime,
        pets: &cp.pets,
        puppetmaster: &cp.puppetmaster,
        feedback: &cp.puppetmaster_feedback,
        toolkit: &cp.puppetmaster_toolkit,
        circuits: &cp.puppetmaster_circuits,
        career: cp.career,
        health: cp.health,
        scene,
        population: cp.area_identity,
        tick: cp.clock.ticks(),
        round: cp.practice,
        group_active: cp.battle_group.active(),
    })
}

/// Explicitly seeded domain prerequisites and analytical geometry, followed by
/// the real owner-admission callback. This is not an earned/ordinary entry proof.
#[cfg(test)]
pub(super) fn fixture() -> Authority {
    use crate::{
        area::{Actor, Binding, Definition, Role},
        puppetmaster_trial_instance as instance,
    };
    let mut h = puppetmaster_actions::fixture(66);
    h.state.pets = Default::default();
    h.state.practice = None;
    h.state.battle_group = Default::default();
    h.state.auto_attack = None;
    h.state.puppetmaster_effects.adopt();
    h.state.puppetmaster_triggers.adopt();
    h.state.puppetmaster_feedback.adopt();
    h.state.puppetmaster_circuits.adopt();
    h.state.puppetmaster_damage.adopt();
    h.state.puppetmaster_toolkit.adopt();
    h.state.puppetmaster_trial_runtime.adopt();
    h.state.puppetmaster_instance.adopt();
    let actors = vec![
        Actor {
            id: 0x0108b224,
            source_row: 544,
            name: "Burning Circle".into(),
            home: Vec3::new(-156., 26.666868, 135.),
            radius: 0.1,
            height: 0.8,
            role: Role::Interactable,
        },
        Actor {
            id: 0x0108b223,
            source_row: 543,
            name: "Burning Circle".into(),
            home: Vec3::new(-520., -160., -210.),
            radius: 0.1,
            height: 0.8,
            role: Role::Interactable,
        },
        Actor {
            id: trial::MENTOR_ACTOR,
            source_row: 1000,
            name: "Puppetmaster Mentor".into(),
            home: Vec3::new(-156., 25.250616, 118.),
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        },
    ];
    let area = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: trial::ARENA_SCENE,
                area_ordinal: 139,
                entity_slot: 6859,
                entity_source: 0x2667ffb395626ba2,
                area_source: 0xb297813519156883,
            },
            actors,
            Vec3::new(-531., -160.25124, -211.),
        )
        .unwrap(),
    );
    instance::validate_derived(&area).unwrap();
    h.state.npcs = area
        .actors()
        .iter()
        .map(|a| Npc {
            id: a.id,
            name: a.name.clone(),
            position: a.home,
            pages: Vec::new(),
        })
        .collect();
    let floor = 25.250616;
    h.state.collision = std::sync::Arc::new(CollisionWorld::new([
        [
            [-200., floor, 80.],
            [-100., floor, 160.],
            [-100., floor, 80.],
        ],
        [
            [-200., floor, 80.],
            [-200., floor, 160.],
            [-100., floor, 160.],
        ],
    ]));
    h.state.player.position = Vec3::new(-156., floor, 121.);
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
    h.state.area = Some(area);
    h.state.puppetmaster_trial_runtime_available = true;
    h.state.puppetmaster_trial_source_available = true;
    assert!(h
        .state
        .puppetmaster_trial
        .accept_proof(h.state.career, true, h.state.inventory, h.state.storage)
        .unwrap());
    // Seeded pure source evidence establishes the domain attempt only.
    assert!(h
        .state
        .puppetmaster_trial
        .proof
        .record_victory(162, trial::acquisition::SOURCE_ACTOR, 1)
        .unwrap());
    assert!(h
        .state
        .puppetmaster_trial
        .proof
        .claim(&mut h.state.inventory, h.state.storage)
        .unwrap());
    assert!(h.state.puppetmaster_trial.invite(true).unwrap());
    let attempt = trial::progress::Attempt {
        number: 1,
        scene: trial::ARENA_SCENE,
        population: instance::derived_population(),
        owner: trial::MENTOR_ACTOR,
    };
    assert!(h
        .state
        .puppetmaster_trial
        .admit_attempt(attempt, &mut h.state.inventory, h.state.storage)
        .unwrap());
    assert!(h
        .state
        .puppetmaster_instance
        .bind(instance::Binding {
            attempt,
            base_population: instance::BASE_POPULATION,
            return_scene: instance::RETURN_SCENE,
            return_population: 1
        })
        .unwrap());
    h.state.career.set_solo_trial(true).unwrap();
    let round = Round::for_bound_enemy(
        crate::practice::Opponent::Area(trial::MENTOR_ACTOR),
        h.state.health.hp,
        h.state.career,
        runtime::owner_reference().unwrap(),
    )
    .unwrap();
    h.state.practice = Some(round);
    h.state.selected_target = Some(trial::MENTOR_ACTOR);
    on_new_owner_round(&mut h.state, round).unwrap();
    h
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_actual_runtime_engages_once_with_real_configured_harlequin_resources() {
        let mut h = fixture();
        let p = h.state.pets.hostile();
        assert_eq!((p.hp(), p.mp(), p.level()), (870, 395, 70));
        assert_eq!(
            h.state.puppetmaster_trial.boss.valkeng_generation(),
            Some(p.generation())
        );
        let before = h.checkpoint();
        let round = h.state.practice.unwrap();
        assert!(on_new_owner_round(&mut h.state, round).is_err());
        assert_eq!(h.checkpoint(), before);
        validate_checkpoint(&h.checkpoint(), trial::ARENA_SCENE).unwrap();
    }
    #[test]
    fn puppetmaster_actual_runtime_owner_tp_pool_is_distinct_and_bounded() {
        let mut h = fixture();
        assert_eq!(owner_tp(&h.state, trial::MENTOR_ACTOR), Some(0));
        assert_eq!(
            credit_owner_tp(&mut h.state, trial::MENTOR_ACTOR, 4000),
            Some(3000)
        );
        assert_eq!(
            drain_owner_tp(&mut h.state, trial::MENTOR_ACTOR, 1250),
            Some(1250)
        );
        assert_eq!(owner_tp(&h.state, trial::MENTOR_ACTOR), Some(1750));
        assert_eq!(credit_owner_tp(&mut h.state, 0x0108b019, 100), None);
    }
    #[test]
    fn puppetmaster_actual_runtime_dead_pet_never_grants_owner_victory_or_respawns() {
        let mut h = fixture();
        let generation = h.state.pets.hostile().generation();
        h.state.pets.hostile_mut().receive_damage(u16::MAX);
        finish_outcome(&mut h.state).unwrap();
        assert!(h.state.puppetmaster_trial.boss.valkeng_defeated());
        assert_eq!(h.state.puppetmaster_trial.progress.phase(), Phase::Engaged);
        let round = h.state.practice.unwrap();
        assert!(on_new_owner_round(&mut h.state, round).is_err());
        assert_eq!(h.state.pets.hostile().generation(), generation);
    }
    #[test]
    fn puppetmaster_actual_runtime_generic_terminal_retirement_is_not_a_valkeng_defeat() {
        for player_defeated in [false, true] {
            let mut h = fixture();
            assert!(h.state.pets.hostile().alive());
            let generation = h.state.pets.hostile().generation();
            if player_defeated {
                h.state.health.hp = 0;
                let r = h.state.practice.as_mut().unwrap();
                r.player_hp = 0;
                r.finish(Outcome::Lost);
            } else {
                h.state.practice.as_mut().unwrap().support_damage(u16::MAX);
            }
            // Exercise the genuine generic cleanup ordering before PPQ has
            // observed the owner/player outcome. No PET damage was delivered.
            pet_actions::settle_lifecycle(&mut h.state).unwrap();
            assert!(!h.state.pets.hostile().present());
            assert_eq!(h.state.pets.hostile().generation(), generation);
            finish_outcome(&mut h.state).unwrap();
            assert_eq!(
                h.state.puppetmaster_trial.progress.phase(),
                if player_defeated {
                    Phase::Lost
                } else {
                    Phase::Won
                }
            );
            assert!(!h.state.puppetmaster_trial.boss.valkeng_defeated());
            let before = h.checkpoint();
            finish_outcome(&mut h.state).unwrap();
            assert_eq!(h.checkpoint(), before);
        }
    }

    #[test]
    fn puppetmaster_actual_runtime_defeat_precedes_actual_owner_concession_and_keeps_terminal_inside(
    ) {
        let mut h = fixture();
        h.state.practice.as_mut().unwrap().support_damage(3000);
        h.state.health.hp = 0;
        finish_outcome(&mut h.state).unwrap();
        assert_eq!(h.state.puppetmaster_trial.progress.phase(), Phase::Lost);
        assert!(h.state.puppetmaster_trial.progress.inside());
        assert!(!h.state.pets.hostile().present());
        assert!(!h.state.puppetmaster_trial.boss.valkeng_defeated());
        let before = h.checkpoint();
        finish_outcome(&mut h.state).unwrap();
        assert_eq!(h.checkpoint(), before);
    }
}
