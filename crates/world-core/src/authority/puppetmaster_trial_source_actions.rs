//! Testimony transactions with a narrow adopted137 retry/replay extension.
use super::*;
use crate::{
    artifact_chains::Piece,
    jobs::Job,
    pets::Target,
    practice::{Opponent, Outcome, Round},
    puppetmaster_feedback::Key,
    puppetmaster_trial::acquisition::{self, Stage},
    puppetmaster_trial_witness::{self as witness, Action},
};

fn eligible(s: &State) -> bool {
    s.puppetmaster_trial_source_available
        && s.puppetmaster_toolkit.adopted()
        && crate::campaign::nation_play(s.career.campaign())
        && acquisition::eligibility(
            s.career,
            s.puppetmaster_rewards.three_artifact_quests_complete(),
        )
        .is_none()
        && crate::job_content::rules_for(s.career).is_ok_and(|r| matches!(r.level_cap(), 70..=99))
        && s.health.hp > 0
        && !s.stars.inside()
        && !s.stars.in_trial()
        && !s.career.solo_trial()
        && s.castle_zvahl_challenge.phase() != crate::castle_zvahl_challenge::Phase::Active
}

impl State {
    pub fn puppetmaster_trial_source_blocker(&self, action: Action) -> Option<&'static str> {
        if !eligible(self) {
            return Some(
                "Earn PUP66, all three artifact quests, PTK and cap70/75 with source content available; finish active trials and Keep circuits",
            );
        }
        if self.puppetmaster_trial_runtime.adopted() {
            if !self.puppetmaster_instance.adopted()
                || !self.puppetmaster_trial_runtime_available
                || self.puppetmaster_instance.active()
                || self.puppetmaster_trial.progress.inside()
                || matches!(
                    self.puppetmaster_trial.progress.phase(),
                    crate::puppetmaster_trial::progress::Phase::Invited
                        | crate::puppetmaster_trial::progress::Phase::Won
                )
                || self.puppetmaster_trial.boss.used()
                || self.puppetmaster_trial_request.is_some()
            {
                return Some("Finish the checked trial travel or report before a new proof");
            }
        } else if self.puppetmaster_trial.progress.phase()
            != crate::puppetmaster_trial::progress::Phase::Idle
            || self.puppetmaster_trial.progress.attempts() != 0
            || self.puppetmaster_trial.boss.used()
            || self.puppetmaster_trial.last_admitted_cycle() != 0
            || self.puppetmaster_trial.proof.stage() == Stage::Spent
        {
            return Some("Only the source testimony chain is available");
        }
        match action {
            Action::Adopt if self.puppetmaster_witness.adopted() => {
                return Some("Puppetmaster testimony source policy already adopted");
            }
            Action::AcceptProof | Action::ClaimProof if !self.puppetmaster_witness.adopted() => {
                return Some("Adopt the Puppetmaster testimony source policy first");
            }
            Action::AcceptProof
                if matches!(
                    self.puppetmaster_trial.proof.stage(),
                    Stage::Accepted | Stage::Ready
                ) =>
            {
                return Some("Finish the current proof and claim its testimony first");
            }
            Action::ClaimProof
                if self.puppetmaster_trial.proof.stage() != Stage::Ready
                    || self.puppetmaster_witness.phase() != witness::Phase::Witnessed =>
            {
                return Some("Record a new accepted source victory first");
            }
            _ => {}
        }
        if matches!(action, Action::AcceptProof | Action::ClaimProof)
            && (self.inventory.count(acquisition::TESTIMONY) > 0
                || self.storage.count(acquisition::TESTIMONY) > 0)
        {
            return Some("Puppetmaster testimony already owned in bag or storage");
        }
        if action == Action::ClaimProof {
            let mut bag = self.inventory;
            if !bag.add(acquisition::TESTIMONY, 1) {
                return Some("Make room in your bag for the earned Puppetmaster testimony");
            }
        }
        if self.pets.player().present() || self.pets.hostile().present() {
            return Some("Dismiss active pets first");
        }
        if self.battle_group.active() || self.auto_attack.is_some() {
            return Some("Finish the encounter first");
        }
        if self.projectile.busy()
            || self.ranged_weapon_skill.pending().is_some()
            || self.ranger.channel().is_some()
            || self.summoner.summon().is_some()
            || self.summoner.payment().is_some()
            || self.puppetmaster.player.pending.is_some()
            || self.puppetmaster.hostile.pending.is_some()
            || self.puppetmaster_feedback.player.pending.is_some()
            || self.puppetmaster_feedback.hostile.pending.is_some()
            || self.puppetmaster_feedback.player.channel.is_some()
            || self.puppetmaster_feedback.hostile.channel.is_some()
            || self.puppetmaster_circuits.player.pending.is_some()
            || self.puppetmaster_circuits.hostile.pending.is_some()
            || self.puppetmaster_toolkit.player.pending.is_some()
            || self.puppetmaster_toolkit.hostile.pending.is_some()
            || self.practice.is_some_and(|r| r.player_swing.is_some())
            || crate::party::Member::ALL
                .into_iter()
                .any(|m| self.party_battle.casting_pose(m).is_some())
        {
            return Some("Finish paid actions first");
        }
        self.lifecycle_blocker(true)
            .or_else(|| self.player_asleep().then_some("You are asleep"))
            .or_else(|| self.puppetmaster_source_blocker(acquisition::STATION_ACTOR))
    }
}

impl Authority {
    pub fn puppetmaster_trial_source_action(&mut self, action: Action) -> Result<bool, String> {
        if self.movement != Vec2::ZERO
            || self
                .state
                .puppetmaster_trial_source_blocker(action)
                .is_some()
        {
            return Ok(false);
        }
        let mut next = self.state.clone();
        let changed = match action {
            Action::Adopt => next.puppetmaster_witness.adopt(),
            Action::AcceptProof => {
                if !next.puppetmaster_trial.accept_proof(
                    next.career,
                    next.puppetmaster_rewards.three_artifact_quests_complete(),
                    next.inventory,
                    next.storage,
                )? {
                    return Ok(false);
                }
                next.puppetmaster_witness
                    .new_accept(next.puppetmaster_trial.proof)?;
                true
            }
            Action::ClaimProof => next
                .puppetmaster_trial
                .proof
                .claim(&mut next.inventory, next.storage)?,
        };
        if !changed {
            return Ok(false);
        }
        next.puppetmaster_trial
            .validate_inventory(next.inventory, next.storage)?;
        validate_source_context(&next)?;
        self.state = next;
        Ok(true)
    }
}

pub(super) fn validate_source_context(s: &State) -> Result<(), String> {
    if s.puppetmaster_trial_runtime.adopted() {
        crate::puppetmaster_trial_runtime_context::validate_runtime(
            source_context(s),
            s.puppetmaster_witness,
            s.puppetmaster_instance,
            s.puppetmaster_trial_effects,
            s.pets,
        )
    } else {
        s.puppetmaster_witness.validate_context(source_context(s))
    }
}

pub(super) fn source_context(s: &State) -> witness::Context<'_> {
    witness::Context {
        trial: &s.puppetmaster_trial,
        career: s.career,
        rewards: &s.puppetmaster_rewards,
        toolkit: &s.puppetmaster_toolkit,
        feedback: &s.puppetmaster_feedback,
        scene: s.area.as_ref().map_or(0, |a| a.binding().scene),
        population: s.area.as_ref().map_or(0, |a| a.identity()),
        source_round: s.round_for_actor(acquisition::SOURCE_ACTOR),
        tick: s.clock.ticks(),
        health: s.health,
        source_available: s.puppetmaster_trial_source_available,
        circuit_active: s.castle_zvahl_challenge.phase()
            == crate::castle_zvahl_challenge::Phase::Active,
    }
}

/// Trusted new-admission callback only. Queries, target switches and restore
/// must not call this. The caller stages the round/key and this capture before
/// publishing or paying the action that admitted that genuinely new lifetime.
pub(super) fn capture_trial_source(
    s: &mut State,
    admitted: Round,
    fresh_key: Key,
) -> Result<bool, String> {
    if !eligible(s)
        || !keep_source_access(s, acquisition::SOURCE_ACTOR)
        || !s.puppetmaster_witness.adopted()
        || s.puppetmaster_witness.phase() == witness::Phase::Captured
        || s.puppetmaster_trial.proof.stage() != Stage::Accepted
        || admitted.opponent != Opponent::Area(acquisition::SOURCE_ACTOR)
        || !admitted.active()
        || admitted.enemy_hp == 0
        || admitted.surge_tier() != 0
        || s.round_for_actor(acquisition::SOURCE_ACTOR) != Some(admitted)
        || fresh_key.target != Target::Enemy(acquisition::SOURCE_ACTOR)
        || s.pfd_key(fresh_key.target) != Some(fresh_key)
        || s.pfd_cell(fresh_key).is_none()
    {
        return Ok(false);
    }
    let Some(reference) = admitted.enemy_reference() else {
        return Ok(false);
    };
    let area = s
        .area
        .as_ref()
        .ok_or("Source encounter lost its population")?;
    if s.puppetmaster_feedback.scene != area.binding().scene
        || s.puppetmaster_feedback.population != area.identity()
    {
        return Err("Source lifetime belongs to a different PFD population".into());
    }
    let mut next = s.clone();
    let captured = next.puppetmaster_witness.capture(
        next.puppetmaster_trial.proof,
        witness::Capture {
            cycle: next.puppetmaster_trial.proof.cycle(),
            area: area.binding().area_ordinal,
            level: crate::melee_skills::career_level(next.career),
            scene: area.binding().scene,
            population: area.identity(),
            actor: acquisition::SOURCE_ACTOR,
            reference,
            fresh_key,
            tick: next.clock.ticks(),
            max_hp: admitted.max_hp(),
        },
    )?;
    if captured.is_none() {
        return Ok(false);
    }
    validate_source_context(&next)?;
    *s = next;
    Ok(true)
}

/// Trusted NEW actual victory fanout only, before source/wave replacement.
/// The captured origin proves earlier admission; previous_active is a fact of
/// this callback, not an invented Round or a query of a historical Won state.
/// A live post-kill target key is deliberately neither queried nor allocated.
pub(super) fn record_trial_source_victory(
    s: &mut State,
    won: Round,
    captured_key: Key,
) -> Result<bool, String> {
    if !eligible(s)
        || !s.puppetmaster_witness.adopted()
        || won.opponent != Opponent::Area(acquisition::SOURCE_ACTOR)
        || won.outcome != Outcome::Won
        || won.enemy_hp != 0
        || won.surge_tier() != 0
    {
        return Ok(false);
    }
    let Some(origin) = s.puppetmaster_witness.origin() else {
        return Ok(false);
    };
    let Some(reference) = won.enemy_reference() else {
        return Ok(false);
    };
    let Some(area) = s.area.as_ref() else {
        return Ok(false);
    };
    let mut next = s.clone();
    if !next.puppetmaster_witness.resolve(
        &mut next.puppetmaster_trial.proof,
        witness::Victory {
            serial: origin.serial,
            cycle: origin.cycle,
            scene: area.binding().scene,
            population: area.identity(),
            actor: acquisition::SOURCE_ACTOR,
            reference,
            key: captured_key,
            tick: next.clock.ticks(),
            max_hp: won.max_hp(),
            previous_active: true,
            now_won: won.outcome == Outcome::Won,
            enemy_hp: won.enemy_hp,
            player_alive: next.health.hp > 0,
            current_main_pup: next.career.main() == Some(Job::Puppetmaster),
            current_level: crate::melee_skills::career_level(next.career),
        },
    )? {
        return Ok(false);
    }
    next.puppetmaster_trial
        .validate_inventory(next.inventory, next.storage)?;
    validate_source_context(&next)?;
    *s = next;
    Ok(true)
}

/// Actual encounter retirement only. Disengaging autoattack is insufficient.
pub(super) fn retire_trial_source(s: &mut State, key: Key) -> Result<bool, String> {
    let Some(origin) = s.puppetmaster_witness.origin() else {
        return Ok(false);
    };
    if key.target != Target::Enemy(acquisition::SOURCE_ACTOR) {
        return Ok(false);
    }
    let mut next = s.puppetmaster_witness;
    if !next.cancel_capture(origin.serial, key.epoch) {
        return Ok(false);
    }
    next.validate()?;
    s.puppetmaster_witness = next;
    Ok(true)
}

/// Only exempts this exact source from the Castle challenge visibility mask.
/// The caller must still apply ordinary death, respawn and movement visibility.
pub(super) fn keep_source_access(s: &State, actor: u32) -> bool {
    if !s.puppetmaster_trial_source_available
        || s.health.hp == 0
        || s.career.main() != Some(Job::Puppetmaster)
        || !crate::campaign::nation_play(s.career.campaign())
        || !s.puppetmaster_rewards.starter_earned()
        || s.stars.inside()
        || s.career.solo_trial()
        || s.castle_zvahl_challenge.phase() == crate::castle_zvahl_challenge::Phase::Active
    {
        return false;
    }
    let Some(area) = s.area.as_deref() else {
        return false;
    };
    if area.binding().scene != 0x274d398973d8dfb2
        || area.binding().area_ordinal != acquisition::SOURCE_AREA
        || crate::landscapes::validate(area).is_err()
        || area
            .actor(actor)
            .is_none_or(|a| a.role != crate::area::Role::Hostile || a.name != "Demon Knight")
    {
        return false;
    }
    let quest = [Piece::Weapon, Piece::Head].into_iter().any(|piece| {
        let row = crate::puppetmaster_gear::step(piece);
        row.actor == actor
            && row.area == area.binding().area_ordinal
            && s.puppetmaster_rewards.quest_stage(piece) == 1
            && crate::melee_skills::career_level(s.career) >= row.quest_level
    });
    quest
        || actor == acquisition::SOURCE_ACTOR
            && eligible(s)
            && s.puppetmaster_witness.adopted()
            && s.puppetmaster_trial.proof.stage() == Stage::Accepted
            && matches!(
                s.puppetmaster_witness.phase(),
                witness::Phase::Idle | witness::Phase::Captured
            )
            && s.puppetmaster_trial.proof.cycle() == s.puppetmaster_witness.accepted_cycle()
            && s.puppetmaster_witness.accepted_cycle()
                > s.puppetmaster_witness.last_resolved_cycle()
}

#[cfg(test)]
pub(super) fn test_fixture() -> Authority {
    tests::baseline()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::{Actor, Binding, Definition, Role};
    use std::sync::Arc;

    // Analytical geometry and seeded earned prerequisites only. These tests do
    // not certify the AF route, real source victory or disk/arena admission.
    fn place(h: &mut Authority, keep: bool) {
        let actors = if keep {
            [0x010a2007, acquisition::SOURCE_ACTOR]
                .into_iter()
                .enumerate()
                .map(|(i, id)| Actor {
                    id,
                    source_row: if i == 0 { 7 } else { 191 },
                    name: "Demon Knight".into(),
                    home: Vec3::new(i as f32 * 4. - 2., 0., 2.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                })
                .collect()
        } else {
            vec![Actor {
                id: acquisition::STATION_ACTOR,
                source_row: 97,
                name: "Endracion".into(),
                home: Vec3::new(0., 0., 2.),
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }]
        };
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: if keep {
                        0x274d398973d8dfb2
                    } else {
                        crate::campaign::SOUTHERN_SAN_DORIA
                    },
                    area_ordinal: if keep { 162 } else { 230 },
                    entity_slot: if keep { 6882 } else { 6950 },
                    entity_source: 31,
                    area_source: 41,
                },
                actors,
                Vec3::ZERO,
            )
            .unwrap(),
        );
        h.state.collision = Arc::new(CollisionWorld::new([
            [[-100., 0., -100.], [100., 0., 100.], [100., 0., -100.]],
            [[-100., 0., -100.], [-100., 0., 100.], [100., 0., 100.]],
        ]));
        h.state.player.position = Vec3::ZERO;
        h.state.practice = None;
        h.state.battle_group = Default::default();
        h.state.auto_attack = None;
        h.state.selected_target = None;
        h.state.area_combat = crate::area_combat::Population::new(&area);
        h.state.area_motion =
            crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
        h.state.area = Some(area);
        h.state.puppetmaster_trial_source_available = true;
        h.movement = Vec2::ZERO;
    }

    pub(super) fn baseline() -> Authority {
        let mut h = super::super::puppetmaster_actions::fixture(66);
        place(&mut h, false);
        assert!(h.state.puppetmaster_effects.adopt());
        assert!(h.state.puppetmaster_triggers.adopt());
        assert!(h.state.puppetmaster_feedback.adopt());
        assert!(h.state.puppetmaster_circuits.adopt());
        assert!(h.state.puppetmaster_damage.adopt());
        assert!(h.state.puppetmaster_toolkit.adopt());
        for (i, piece) in [Piece::Weapon, Piece::Legs, Piece::Head]
            .into_iter()
            .enumerate()
        {
            let row = crate::puppetmaster_gear::step(piece);
            let tick = i as u64 * 2 + 1;
            assert!(h
                .state
                .puppetmaster_rewards
                .start_quest(piece, tick)
                .unwrap());
            assert!(h
                .state
                .puppetmaster_rewards
                .record_victory(row.area, row.actor, tick + 1)
                .unwrap());
            assert!(h.state.puppetmaster_rewards.claim(piece).unwrap());
        }
        h
    }

    #[test]
    fn puppetmaster_trial_source_adopt_and_accept_only_change_their_explicit_records() {
        let mut h = baseline();
        let mut expected = h.checkpoint();
        assert!(expected.puppetmaster_witness.adopt());
        assert_eq!(
            h.state.puppetmaster_trial_source_blocker(Action::Adopt),
            None
        );
        assert!(h.puppetmaster_trial_source_action(Action::Adopt).unwrap());
        assert_eq!(h.checkpoint(), expected);
        assert!(!h.puppetmaster_trial_source_action(Action::Adopt).unwrap());
        assert_eq!(h.checkpoint(), expected);
        assert!(expected
            .puppetmaster_trial
            .accept_proof(h.state.career, true, h.state.inventory, h.state.storage)
            .unwrap());
        {
            let expected = expected.data_mut();
            expected
                .puppetmaster_witness
                .new_accept(expected.puppetmaster_trial.proof)
                .unwrap();
        }
        assert!(h
            .puppetmaster_trial_source_action(Action::AcceptProof)
            .unwrap());
        assert_eq!(h.checkpoint(), expected);
        assert_eq!(
            h.state
                .puppetmaster_trial_source_blocker(Action::AcceptProof),
            Some("Finish the current proof and claim its testimony first")
        );
        assert!(!h
            .puppetmaster_trial_source_action(Action::AcceptProof)
            .unwrap());
        assert!(!h
            .puppetmaster_trial_source_action(Action::ClaimProof)
            .unwrap());
        assert_eq!(h.checkpoint(), expected);
        assert_eq!(h.state.inventory.count(acquisition::TESTIMONY), 0);
    }

    #[test]
    fn puppetmaster_trial_source_refusals_do_not_adopt_or_accept() {
        for case in 0..5 {
            let mut h = baseline();
            match case {
                0 => h.state.puppetmaster_trial_source_available = false,
                1 => h.state.puppetmaster_toolkit = Default::default(),
                2 => h.state.player.position = Vec3::new(10., 0., 0.),
                3 => h.state.health.hp = 0,
                4 => h.movement = Vec2::X,
                _ => unreachable!(),
            }
            let before = h.checkpoint();
            assert!(!h.puppetmaster_trial_source_action(Action::Adopt).unwrap());
            assert!(!h
                .puppetmaster_trial_source_action(Action::AcceptProof)
                .unwrap());
            assert_eq!(h.checkpoint(), before, "refusal case {case}");
        }
    }

    #[test]
    fn puppetmaster_trial_source_duplicate_carried_testimony_preserves_accepted_state() {
        let mut h = baseline();
        assert!(h.puppetmaster_trial_source_action(Action::Adopt).unwrap());
        assert!(h.state.inventory.add(acquisition::TESTIMONY, 1));
        let before = h.checkpoint();
        assert_eq!(
            h.state
                .puppetmaster_trial_source_blocker(Action::AcceptProof),
            Some("Puppetmaster testimony already owned in bag or storage")
        );
        assert!(!h
            .puppetmaster_trial_source_action(Action::AcceptProof)
            .unwrap());
        assert_eq!(h.checkpoint(), before);
    }

    #[test]
    fn puppetmaster_trial_source_keep_artifact_access_has_no_circular_trial_prerequisite() {
        let mut h = super::super::puppetmaster_actions::fixture(40);
        place(&mut h, true);
        assert!(h
            .state
            .puppetmaster_rewards
            .start_quest(Piece::Weapon, 1)
            .unwrap());
        assert!(!h.state.puppetmaster_witness.adopted());
        assert!(!h.state.puppetmaster_toolkit.adopted());
        assert!(keep_source_access(&h.state, 0x010a2007));
        assert!(!keep_source_access(&h.state, acquisition::SOURCE_ACTOR));
        assert!(!keep_source_access(&h.state, 0x010a2008));
        h.state.castle_zvahl_challenge_available = true;
        assert!(h.state.npc_visible(0x010a2007));
        assert!(!h.state.npc_visible(acquisition::SOURCE_ACTOR));
        h.state.puppetmaster_trial_source_available = false;
        assert!(!keep_source_access(&h.state, 0x010a2007));
        assert!(!h.state.npc_visible(0x010a2007));
    }

    #[test]
    fn puppetmaster_trial_source_keep_head50_access_retires_after_claim_and_excludes_circuits() {
        let mut h = super::super::puppetmaster_actions::fixture(50);
        place(&mut h, true);
        for (i, piece) in [Piece::Weapon, Piece::Legs].into_iter().enumerate() {
            let row = crate::puppetmaster_gear::step(piece);
            let tick = i as u64 * 2 + 1;
            assert!(h
                .state
                .puppetmaster_rewards
                .start_quest(piece, tick)
                .unwrap());
            assert!(h
                .state
                .puppetmaster_rewards
                .record_victory(row.area, row.actor, tick + 1)
                .unwrap());
            assert!(h.state.puppetmaster_rewards.claim(piece).unwrap());
        }
        assert!(h
            .state
            .puppetmaster_rewards
            .start_quest(Piece::Head, 5)
            .unwrap());
        assert!(keep_source_access(&h.state, acquisition::SOURCE_ACTOR));
        assert!(!h.state.puppetmaster_toolkit.adopted());
        assert!(!h.state.puppetmaster_witness.adopted());
        // This is a seeded AF prerequisite receipt, never a testimony victory.
        assert!(h
            .state
            .puppetmaster_rewards
            .record_victory(162, acquisition::SOURCE_ACTOR, 6)
            .unwrap());
        assert!(h.state.puppetmaster_rewards.claim(Piece::Head).unwrap());
        assert!(!keep_source_access(&h.state, acquisition::SOURCE_ACTOR));

        let mut h = super::super::puppetmaster_actions::fixture(75);
        place(&mut h, true);
        assert!(h
            .state
            .puppetmaster_rewards
            .start_quest(Piece::Weapon, 1)
            .unwrap());
        assert!(keep_source_access(&h.state, 0x010a2007));
        h.state
            .castle_zvahl_challenge
            .enter(h.state.career, 162, true)
            .unwrap();
        assert!(!keep_source_access(&h.state, 0x010a2007));
    }

    #[test]
    fn puppetmaster_trial_source_keep_proof_access_requires_the_current_witness_cycle() {
        let mut h = baseline();
        assert!(h.puppetmaster_trial_source_action(Action::Adopt).unwrap());
        assert!(h
            .puppetmaster_trial_source_action(Action::AcceptProof)
            .unwrap());
        place(&mut h, true);
        assert!(keep_source_access(&h.state, acquisition::SOURCE_ACTOR));
        h.state.castle_zvahl_challenge_available = true;
        assert!(h.state.npc_visible(acquisition::SOURCE_ACTOR));

        // Negative corruption fixture: an adopted record without the accepted
        // cycle must not expose the source by borrowing the unrelated proof.
        h.state.puppetmaster_witness = Default::default();
        assert!(h.state.puppetmaster_witness.adopt());
        assert!(!keep_source_access(&h.state, acquisition::SOURCE_ACTOR));
        assert!(!h.state.npc_visible(acquisition::SOURCE_ACTOR));
    }

    #[test]
    fn puppetmaster_trial_source_keep_access_preserves_ordinary_enemy_death_mask() {
        let mut h = super::super::puppetmaster_actions::fixture(40);
        place(&mut h, true);
        assert!(h
            .state
            .puppetmaster_rewards
            .start_quest(Piece::Weapon, 1)
            .unwrap());
        h.state.castle_zvahl_challenge_available = true;
        assert!(keep_source_access(&h.state, 0x010a2007));
        assert!(h.state.npc_visible(0x010a2007));
        let mut dead = Round::for_career(
            Opponent::Area(0x010a2007),
            h.state.health.hp,
            h.state.career,
        )
        .unwrap();
        // Analytical death-mask fixture only, not earned kill/proof evidence.
        dead.support_damage(u16::MAX);
        assert_eq!(dead.outcome, Outcome::Won);
        h.state.area_combat.resolve(Some(dead));
        h.state.area_motion.resolve_participants(
            h.state.area.as_deref(),
            &h.state.area_combat,
            &[Some(dead)],
        );
        assert!(keep_source_access(&h.state, 0x010a2007));
        assert!(!h.state.npc_visible(0x010a2007));
    }

    #[test]
    fn puppetmaster_trial_source_capture_and_retirement_require_the_exact_active_lifetime() {
        let mut h = baseline();
        assert!(h.puppetmaster_trial_source_action(Action::Adopt).unwrap());
        assert!(h
            .puppetmaster_trial_source_action(Action::AcceptProof)
            .unwrap());
        place(&mut h, true);
        let round = Round::for_career(
            Opponent::Area(acquisition::SOURCE_ACTOR),
            h.state.health.hp,
            h.state.career,
        )
        .unwrap();
        assert!(round.active() && round.enemy_hp > 0);
        h.state.practice = Some(round);
        let area = h.state.area.as_ref().unwrap();
        h.state.puppetmaster_feedback.scene = area.binding().scene;
        h.state.puppetmaster_feedback.population = area.identity();
        let key = h
            .state
            .puppetmaster_feedback
            .allocate(Target::Enemy(acquisition::SOURCE_ACTOR))
            .unwrap();
        let wrong = Key {
            epoch: key.epoch + 1,
            ..key
        };
        let before = h.checkpoint();
        assert!(!capture_trial_source(&mut h.state, round, wrong).unwrap());
        assert_eq!(h.checkpoint(), before);
        assert!(capture_trial_source(&mut h.state, round, key).unwrap());
        let captured = h.checkpoint();
        assert!(!capture_trial_source(&mut h.state, round, key).unwrap());
        assert_eq!(h.checkpoint(), captured);
        assert!(!retire_trial_source(&mut h.state, wrong).unwrap());
        assert_eq!(h.checkpoint(), captured);
        assert!(retire_trial_source(&mut h.state, key).unwrap());
        assert_eq!(h.state.puppetmaster_trial.proof.stage(), Stage::Accepted);
        assert_eq!(h.state.puppetmaster_witness.phase(), witness::Phase::Idle);
        assert_eq!(h.state.inventory.count(acquisition::TESTIMONY), 0);
    }
}
