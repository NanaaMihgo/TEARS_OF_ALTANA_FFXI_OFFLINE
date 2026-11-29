//! Ordinary checked source commands and sealed loaded-world validation.
//! Host owns fresh projection, Journal CAS and publication. Loading costs zero.
use super::*;
use crate::{
    jobs::Job,
    puppetmaster_trial::{
        self as trial,
        acquisition::{self, Stage},
        progress::{Attempt, Phase, Reason},
    },
    puppetmaster_trial_instance as instance,
    puppetmaster_trial_travel::{
        self as travel, Action, EntryPermit, Request as TravelRequest, ReturnPermit,
    },
    puppetmaster_trial_witness as witness,
};
const ARENA_ARRIVAL: Vec3 = Vec3::new(-156., 25.94751, 132.);
fn full_prerequisites(s: &State) -> bool {
    s.puppetmaster_trial_source_available
        && s.puppetmaster_trial_runtime_available
        && s.puppetmaster_witness.adopted()
        && s.puppetmaster_toolkit.adopted()
        && s.puppetmaster_feedback.adopted()
        && s.puppetmaster_circuits.adopted()
        && crate::campaign::nation_play(s.career.campaign())
        && s.career.main() == Some(Job::Puppetmaster)
        && crate::melee_skills::career_level(s.career) >= 66
        && s.puppetmaster_rewards.three_artifact_quests_complete()
        && crate::job_content::rules_for(s.career).is_ok_and(|r| matches!(r.level_cap(), 70..=99))
}
fn quiet_source(s: &State) -> Option<&'static str> {
    if s.stars.inside()
        || s.stars.in_trial()
        || s.career.solo_trial()
        || s.puppetmaster_trial.progress.inside()
        || s.puppetmaster_instance.active()
        || s.castle_zvahl_challenge.phase() == crate::castle_zvahl_challenge::Phase::Active
    {
        return Some("Finish the current solo trial or Keep circuit first");
    }
    if s.pets.player().present() || s.pets.hostile().present() {
        return Some("Dismiss active pets before checked trial travel");
    }
    if s.battle_group.active() || s.auto_attack.is_some() || s.shop.is_some() {
        return Some("Finish the encounter or close supplies first");
    }
    if s.projectile.busy()
        || s.ranged_weapon_skill.pending().is_some()
        || s.ranger.channel().is_some()
        || s.summoner.summon().is_some()
        || s.summoner.payment().is_some()
        || s.puppetmaster.player.pending.is_some()
        || s.puppetmaster.hostile.pending.is_some()
        || s.puppetmaster_feedback.player.pending.is_some()
        || s.puppetmaster_feedback.hostile.pending.is_some()
        || s.puppetmaster_feedback.player.channel.is_some()
        || s.puppetmaster_feedback.hostile.channel.is_some()
        || s.puppetmaster_circuits.player.pending.is_some()
        || s.puppetmaster_circuits.hostile.pending.is_some()
        || s.puppetmaster_toolkit.player.pending.is_some()
        || s.puppetmaster_toolkit.hostile.pending.is_some()
        || s.puppetmaster_trial.boss.owner_pending().is_some()
        || s.puppetmaster_trial.boss.pet_pending().is_some()
        || s.practice.is_some_and(|r| r.player_swing.is_some())
        || crate::party::Member::ALL
            .into_iter()
            .any(|m| s.party_battle.casting_pose(m).is_some())
    {
        return Some("Finish all paid actions before checked trial travel");
    }
    s.lifecycle_blocker(true)
        .or_else(|| s.player_asleep().then_some("You are asleep"))
        .or_else(|| s.puppetmaster_source_blocker(acquisition::STATION_ACTOR))
}
fn lineage(s: &State) -> Option<(u32, u64)> {
    let origin = s.puppetmaster_witness.origin()?;
    (s.puppetmaster_witness.phase() == witness::Phase::Witnessed
        && origin.cycle == s.puppetmaster_trial.proof.cycle()
        && origin.serial == s.puppetmaster_witness.last_resolved()
        && s.puppetmaster_witness.accepted_cycle() == origin.cycle
        && s.puppetmaster_witness.last_resolved_cycle() == origin.cycle)
        .then_some((origin.cycle, origin.serial))
}
fn circle_blocker(s: &State) -> Option<&'static str> {
    let area = s.area.as_ref()?;
    if instance::validate_derived(area).is_err() {
        return Some("The exact derived trial room is unavailable");
    }
    let Some(circle) = area.actor(0x0108b224) else {
        return Some("The native arena return circle is absent");
    };
    if circle.role != crate::area::Role::Interactable
        || circle.name != "Burning Circle"
        || circle.home.distance_squared(s.player.position) > 2.5 * 2.5
        || s.collision
            .segment_hit(circle.home + Vec3::Y, s.player.position + Vec3::Y)
            .is_some()
    {
        return Some("Approach the arena Burning Circle within range and sight");
    }
    None
}
impl State {
    pub fn puppetmaster_trial_travel_blocker(&self, action: Action) -> Option<&'static str> {
        if !full_prerequisites(self) {
            return Some(
                "Earn main PUP66, three artifact quests and adopted source/toolkit with the complete trial content",
            );
        }
        if self.puppetmaster_trial_request.is_some() {
            return Some("Finish the pending checked trial journey");
        }
        if action == Action::Exit {
            if !puppetmaster_trial_runtime_actions::active(self) {
                return Some("You are not inside the independent Puppetmaster trial");
            }
            if self.health.hp == 0 {
                return (!(self.puppetmaster_trial.progress.phase() == Phase::Lost
                    && self.puppetmaster_trial.progress.reason() == Reason::Defeat))
                    .then_some("Wait for the actual defeated trial outcome before corpse return");
            }
            if self.paused || self.moving || self.player.motion.airborne() {
                return Some("Stop moving, land and unpause before checked return");
            }
            return circle_blocker(self);
        }
        if let Some(reason) = quiet_source(self) {
            return Some(reason);
        }
        if action == Action::AdoptRuntime {
            return self
                .puppetmaster_trial_runtime
                .adopted()
                .then_some("Independent trial runtime already adopted");
        }
        if !self.puppetmaster_instance.adopted() || !self.puppetmaster_trial_runtime.adopted() {
            return Some("Explicitly adopt the independent trial runtime first");
        }
        if lineage(self).is_none() {
            return Some("Earn the testimony through a fresh witnessed source victory first");
        }
        match action {
            Action::Invite | Action::Enter => {
                if self.puppetmaster_trial.proof.stage() != Stage::Issued
                    || self.inventory.count(acquisition::TESTIMONY) != 1
                    || self.storage.count(acquisition::TESTIMONY) != 0
                {
                    return Some(
                        "Carry exactly one newly earned Puppetmaster testimony and no stored duplicate",
                    );
                }
                if action == Action::Enter
                    && self.puppetmaster_trial.progress.phase() != Phase::Invited
                {
                    return Some("Obtain Endracion's independent trial invitation first");
                }
                if action == Action::Invite
                    && matches!(
                        self.puppetmaster_trial.progress.phase(),
                        Phase::Invited | Phase::Won
                    )
                {
                    return Some(
                        "Use the current invitation or report the completed victory first",
                    );
                }
            }
            Action::Report
                if self.puppetmaster_trial.progress.phase() != Phase::Won
                    || self.puppetmaster_trial.progress.inside() =>
            {
                return Some("Win, make the checked return and report at Endracion first");
            }
            _ => {}
        }
        None
    }
}
impl Authority {
    pub fn take_puppetmaster_trial_request(&mut self) -> Option<TravelRequest> {
        self.state.puppetmaster_trial_request.take()
    }
    pub fn puppetmaster_trial_travel_action(&mut self, action: Action) -> Result<bool, String> {
        if self
            .state
            .puppetmaster_trial_travel_blocker(action)
            .is_some()
            || self.movement != Vec2::ZERO && self.state.health.hp > 0
        {
            return Ok(false);
        }
        let mut n = self.state.clone();
        match action {
            Action::AdoptRuntime => {
                n.puppetmaster_instance.adopt();
                if !n.puppetmaster_trial_runtime.adopt() {
                    return Ok(false);
                }
            }
            Action::Invite => {
                if !n.puppetmaster_trial.invite(true)? {
                    return Ok(false);
                }
            }
            Action::Enter => {
                let area = n
                    .area
                    .as_ref()
                    .ok_or("PUP entry source population absent")?;
                let (cycle, serial) = lineage(&n).ok_or("PUP entry witness lineage absent")?;
                let attempt = Attempt {
                    number: n
                        .puppetmaster_trial
                        .progress
                        .attempts()
                        .checked_add(1)
                        .ok_or("PUP attempt count exhausted")?,
                    scene: trial::ARENA_SCENE,
                    population: instance::derived_population(),
                    owner: trial::MENTOR_ACTOR,
                };
                let binding = instance::Binding {
                    attempt,
                    base_population: instance::BASE_POPULATION,
                    return_scene: area.binding().scene,
                    return_population: area.identity(),
                };
                n.puppetmaster_trial_request = Some(TravelRequest::Entry(EntryPermit::mint(
                    binding, cycle, serial,
                )?));
            }
            Action::Exit => {
                if n.puppetmaster_trial.progress.running() {
                    n.puppetmaster_trial.progress.withdraw();
                    puppetmaster_trial_runtime_actions::finish_outcome(&mut n)?;
                }
                let (cycle, serial) = lineage(&n).ok_or("PUP return witness lineage absent")?;
                let binding = n
                    .puppetmaster_instance
                    .binding()
                    .ok_or("PUP return binding absent")?;
                n.puppetmaster_trial_request = Some(TravelRequest::Return(ReturnPermit::mint(
                    binding,
                    cycle,
                    serial,
                    n.puppetmaster_trial.progress.reason(),
                    n.health.hp == 0,
                )?));
            }
            Action::Report => {
                if !n.puppetmaster_trial.report(
                    &mut n.career,
                    n.stars,
                    n.puppetmaster_rewards,
                    n.puppetmaster_toolkit,
                )? {
                    return Ok(false);
                }
            }
        }
        puppetmaster_trial_source_actions::validate_source_context(&n)?;
        self.state = n;
        Ok(true)
    }
    pub fn prepare_puppetmaster_trial_entry(
        &self,
        permit: &EntryPermit,
        destination: &Authority,
        arrival: &Checkpoint,
    ) -> Result<Box<Checkpoint>, String> {
        if self
            .state
            .puppetmaster_trial_travel_blocker(Action::Enter)
            .is_some()
            || self.movement != Vec2::ZERO
            || self.state.area.as_ref().is_none_or(|a| {
                a.binding().scene != permit.source_scene()
                    || a.identity() != permit.source_population()
            })
            || lineage(&self.state) != Some((permit.proof_cycle(), permit.witness_serial()))
            || self
                .state
                .puppetmaster_trial
                .progress
                .attempts()
                .checked_add(1)
                != Some(permit.attempt().number)
        {
            return Err(
                "PUP entry permit is stale or differs from the actual checked source".into(),
            );
        }
        let area = destination
            .state
            .area
            .as_ref()
            .ok_or("Loaded PUP room has no population")?;
        instance::validate_derived(area)?;
        if !destination.state.puppetmaster_trial_runtime_available
            || !destination.state.puppetmaster_trial_source_available
            || destination.state.area_objective_def.is_some()
            || destination.state.area_loot_def.is_some()
            || destination.state.area_shop_def.is_some()
            || arrival.area_identity != permit.attempt().population
            || arrival.practice.is_some()
            || arrival.battle_group.active()
            || arrival.area_objective.enabled()
            || arrival.area_loot.enabled()
            || arrival.area_shop.enabled()
            || arrival.pets.player().present()
            || arrival.pets.hostile().present()
            || arrival.puppetmaster_trial_effects.used()
            || arrival.puppetmaster_instance != self.state.puppetmaster_instance
            || arrival.puppetmaster_trial != self.state.puppetmaster_trial
            || arrival.puppetmaster_witness != self.state.puppetmaster_witness
            || arrival.puppetmaster_trial_runtime != self.state.puppetmaster_trial_runtime
            || arrival.inventory != self.state.inventory
            || arrival.storage != self.state.storage
            || arrival.health != self.state.health
            || arrival.magic.mana != self.state.magic.mana
            || arrival.tactical.amount() != self.state.tactical.amount()
            || arrival.stars != self.state.stars
        {
            return Err("Loaded PUP entry projection changed paid globals or is not a fresh empty derived instance".into());
        }
        let supported = checked_pose(&destination.state, ARENA_ARRIVAL, 1.)?;
        let mut result = Box::new(arrival.clone());
        let next = result.as_mut();
        let admitted = {
            let d = next.data_mut();
            d.puppetmaster_trial
                .admit_attempt(permit.attempt(), &mut d.inventory, d.storage)?
        };
        if !admitted || !next.puppetmaster_instance.bind(permit.binding())? {
            return Err("PUP room admission was already spent or bound".into());
        }
        next.career = crate::puppetmaster_trial_runtime_context::project_career(
            next.career,
            next.puppetmaster_trial,
            next.puppetmaster_instance,
        )?;
        next.puppetmaster_trial_effects = Default::default();
        let caps = checkpoint_resource_caps(next);
        {
            let d = next.data_mut();
            travel::clamp_solo_resources(&mut d.health, &mut d.magic, caps);
        }
        next.position = supported;
        next.motion = Default::default();
        let mentor = area
            .actor(trial::MENTOR_ACTOR)
            .ok_or("Loaded PUP mentor absent")?;
        let facing = mentor.home - supported;
        next.heading = facing.x.atan2(facing.z);
        next.validate_puppetmaster_trial_source(trial::ARENA_SCENE, true)?;
        puppetmaster_trial_runtime_actions::validate_checkpoint(next, trial::ARENA_SCENE)?;
        Ok(result)
    }
    pub fn validate_puppetmaster_trial_return(
        &self,
        permit: &ReturnPermit,
        destination: &Authority,
        arrival: &Checkpoint,
    ) -> Result<(), String> {
        let s = &self.state;
        if !puppetmaster_trial_runtime_actions::active(s)
            || s.puppetmaster_trial.progress.running()
            || s.puppetmaster_instance.binding() != Some(permit.binding())
            || s.puppetmaster_trial.progress.attempt() != Some(permit.attempt())
            || lineage(s) != Some((permit.proof_cycle(), permit.witness_serial()))
            || s.puppetmaster_trial.progress.reason() != permit.reason()
            || (s.health.hp == 0) != permit.corpse()
            || permit.corpse() && permit.reason() != Reason::Defeat
            || !permit.corpse() && circle_blocker(s).is_some()
        {
            return Err(
                "PUP return permit is stale or lacks the actual terminal/circle context".into(),
            );
        }
        let area = destination
            .state
            .area
            .as_ref()
            .ok_or("PUP return world has no population")?;
        if area.binding().scene != permit.binding().return_scene
            || area.identity() != permit.binding().return_population
            || area
                .actor(acquisition::STATION_ACTOR)
                .is_none_or(|a| a.name != "Endracion" || a.role != crate::area::Role::Interactable)
            || !destination.state.puppetmaster_trial_runtime_available
            || !destination.state.puppetmaster_trial_source_available
        {
            return Err(
                "PUP return destination differs from the frozen ordinary source anchor".into(),
            );
        }
        checked_pose(&destination.state, arrival.position, 0.01)?;
        let mut expected = s.puppetmaster_trial;
        let mut expected_instance = s.puppetmaster_instance;
        if !expected.leave_attempt()? || !expected_instance.leave() {
            return Err("PUP return does not leave an actual terminal attempt".into());
        }
        if arrival.puppetmaster_trial != expected
            || arrival.puppetmaster_instance != expected_instance
            || arrival.puppetmaster_trial_effects.used()
            || arrival.puppetmaster_witness != s.puppetmaster_witness
            || arrival.puppetmaster_trial_runtime != s.puppetmaster_trial_runtime
            || arrival.area_identity != area.identity()
            || arrival.career.solo_trial()
            || arrival.practice.is_some()
            || arrival.battle_group.active()
            || arrival.health.hp != s.health.hp
            || arrival.magic.mana != s.magic.mana
            || arrival.tactical.amount() != s.tactical.amount()
            || arrival.inventory != s.inventory
            || arrival.storage != s.storage
            || arrival.stars != s.stars
        {
            return Err(
                "PUP projected return changed paid resources, proof, outcome or old Stars progress"
                    .into(),
            );
        }
        arrival.validate_puppetmaster_trial_source(area.binding().scene, true)?;
        Ok(())
    }
}
fn checked_pose(s: &State, point: Vec3, tolerance: f32) -> Result<Vec3, String> {
    if !point.is_finite() {
        return Err("PUP checked destination is nonfinite".into());
    }
    let ground = s
        .collision
        .ground(point.xz(), point.y + 1.)
        .ok_or("PUP checked destination has no real ground")?;
    let supported = Vec3::new(point.x, ground.height, point.z);
    if (ground.height - point.y).abs() > tolerance
        || !s.collision.can_stand(supported, 0.3)
        || s.area.as_ref().is_none_or(|a| {
            a.actors().iter().any(|a| {
                crate::collision::BodyObstacle {
                    feet: a.home,
                    radius: a.radius,
                    height: a.height,
                }
                .blocks(supported)
            })
        })
    {
        return Err("PUP checked destination is unsupported, obstructed or occupied".into());
    }
    Ok(supported)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn send(h: &mut Authority, action: Action) -> bool {
        let bytes = super::super::Request {
            sequence: h.next_sequence(),
            command: Command::PuppetmasterTrialTravel(action),
        }
        .encode()
        .unwrap();
        h.receive(&bytes).unwrap()
    }
    // Seeded all-AF/source-victory domain evidence and analytical geometry.
    // Ordinary actual source combat and disk entry are separate host checks.
    fn issued() -> Authority {
        let mut h = puppetmaster_trial_source_actions::test_fixture();
        // The inherited combat fixture has cap75 without an earned Stars record.
        // Seed this focused trial fixture with the coherent cap70 predecessor.
        let mut career = crate::jobs::Career::start_campaign_encounters(
            Job::Puppetmaster,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        career.unlock_first_limit_break().unwrap();
        career.unlock_mountains().unwrap();
        career.unlock_crests().unwrap();
        career.unlock_clouds().unwrap();
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(66)
                    .unwrap(),
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        h.state.career = career;
        h.state.stars = Default::default();
        h.state.health.hp = h.state.resource_caps().hp;
        h.state.magic.mana = h.state.resource_caps().mp;
        h.state.puppetmaster_trial_runtime_available = true;
        assert!(h
            .puppetmaster_trial_source_action(witness::Action::Adopt)
            .unwrap());
        assert!(h
            .puppetmaster_trial_source_action(witness::Action::AcceptProof)
            .unwrap());
        let enemy = crate::enemies::builtin()
            .unwrap()
            .actor(acquisition::SOURCE_ACTOR)
            .unwrap();
        let key = crate::puppetmaster_feedback::Key {
            target: crate::pets::Target::Enemy(acquisition::SOURCE_ACTOR),
            epoch: 1,
        };
        let origin = h
            .state
            .puppetmaster_witness
            .capture(
                h.state.puppetmaster_trial.proof,
                witness::Capture {
                    cycle: 1,
                    area: 162,
                    level: 66,
                    scene: witness::SOURCE_SCENE,
                    population: 19,
                    actor: acquisition::SOURCE_ACTOR,
                    reference: enemy.reference,
                    fresh_key: key,
                    tick: 0,
                    max_hp: enemy.hp,
                },
            )
            .unwrap()
            .unwrap();
        assert!(h
            .state
            .puppetmaster_witness
            .resolve(
                &mut h.state.puppetmaster_trial.proof,
                witness::Victory {
                    serial: origin.serial,
                    cycle: 1,
                    scene: origin.scene,
                    population: origin.population,
                    actor: origin.actor,
                    reference: origin.reference,
                    key,
                    tick: 0,
                    max_hp: origin.max_hp,
                    previous_active: true,
                    now_won: true,
                    enemy_hp: 0,
                    player_alive: true,
                    current_main_pup: true,
                    current_level: 66
                }
            )
            .unwrap());
        assert!(h
            .puppetmaster_trial_source_action(witness::Action::ClaimProof)
            .unwrap());
        // Retire the inherited inactive party target through ordinary command
        // reconciliation before asserting that a later refusal changes nothing.
        h.request(super::super::Request {
            sequence: h.next_sequence(),
            command: Command::Input {
                movement: Vec2::ZERO,
                yaw: 0.,
            },
        })
        .unwrap();
        h
    }
    #[test]
    fn puppetmaster_checked_travel_invite_and_request_cost_zero_and_cannot_duplicate_intent() {
        let mut h = issued();
        let initial = h.checkpoint();
        assert!(!send(&mut h, Action::Enter));
        assert_eq!(h.checkpoint(), initial);
        assert!(send(&mut h, Action::AdoptRuntime));
        assert!(h.state.puppetmaster_instance.adopted());
        let before = h.state.inventory;
        assert!(send(&mut h, Action::Invite));
        assert_eq!(h.state.inventory, before);
        let invited = h.checkpoint();
        assert!(send(&mut h, Action::Enter));
        assert_eq!(h.checkpoint(), invited);
        assert!(!send(&mut h, Action::Enter));
        let Some(TravelRequest::Entry(permit)) = h.take_puppetmaster_trial_request() else {
            panic!("entry permit absent")
        };
        assert_eq!(permit.attempt().number, 1);
        assert_eq!(
            permit.binding().return_population,
            h.state.area.as_ref().unwrap().identity()
        );
        assert_eq!((permit.proof_cycle(), permit.witness_serial()), (1, 1));
        assert_eq!(permit.selection().scene, trial::ARENA_SCENE);
        assert!(h.take_puppetmaster_trial_request().is_none());
        assert_eq!(h.state.inventory.count(acquisition::TESTIMONY), 1);
    }
    #[test]
    fn puppetmaster_checked_travel_adoption_and_invitation_require_real_station_and_unique_testimony(
    ) {
        for case in 0..4 {
            let mut h = issued();
            match case {
                0 => h.state.player.position.x += 10.,
                1 => h.state.puppetmaster_trial_runtime_available = false,
                2 => h.state.health.hp = 0,
                3 => h.movement = Vec2::X,
                _ => unreachable!(),
            }
            let before = h.checkpoint();
            assert!(!send(&mut h, Action::AdoptRuntime));
            assert_eq!(h.checkpoint(), before);
        }
        let mut h = issued();
        assert!(send(&mut h, Action::AdoptRuntime));
        h.state.inventory.remove(acquisition::TESTIMONY, 1);
        let before = h.checkpoint();
        assert!(!send(&mut h, Action::Invite));
        assert_eq!(h.checkpoint(), before);
    }
    fn domain_attempt(h: &mut Authority, win: bool) {
        assert!(h.state.puppetmaster_trial.invite(true).unwrap());
        let attempt = Attempt {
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
        if win {
            h.state.puppetmaster_trial.progress.engage();
            assert!(h
                .state
                .puppetmaster_trial
                .progress
                .observe(trial::progress::Outcome {
                    player_alive: true,
                    owner_hp: 800,
                    owner_max_hp: 3300,
                    valkeng_alive: true
                }));
        } else {
            assert!(h.state.puppetmaster_trial.progress.withdraw());
        }
        assert!(h.state.puppetmaster_trial.leave_attempt().unwrap());
    }
    #[test]
    fn puppetmaster_checked_travel_adopted_retry_renews_cycle_while_legacy135_remains_source_only()
    {
        for adopted in [false, true] {
            let mut h = issued();
            if adopted {
                assert!(send(&mut h, Action::AdoptRuntime));
            }
            domain_attempt(&mut h, false);
            let changed = h
                .puppetmaster_trial_source_action(witness::Action::AcceptProof)
                .unwrap();
            assert_eq!(changed, adopted);
            if adopted {
                assert_eq!(h.state.puppetmaster_trial.proof.cycle(), 2);
                assert_eq!(h.state.puppetmaster_witness.accepted_cycle(), 2);
                assert_eq!(h.state.puppetmaster_witness.last_resolved_cycle(), 1);
                assert!(!h
                    .puppetmaster_trial_source_action(witness::Action::ClaimProof)
                    .unwrap());
                assert_eq!(h.state.inventory.count(acquisition::TESTIMONY), 0);
            }
        }
    }
    #[test]
    fn puppetmaster_checked_travel_returned_report_unlocks_once_and_supports_fresh_earned_replay() {
        let mut h = issued();
        assert!(send(&mut h, Action::AdoptRuntime));
        let stars = h.state.stars;
        domain_attempt(&mut h, true);
        assert!(send(&mut h, Action::Report));
        assert!(h.state.puppetmaster_trial.progress.completed());
        assert_eq!(h.state.stars, stars);
        assert_eq!(
            crate::job_content::rules_for(h.state.career)
                .unwrap()
                .level_cap(),
            75
        );
        let reported = h.checkpoint();
        assert!(!send(&mut h, Action::Report));
        assert_eq!(h.checkpoint(), reported);
        assert!(h
            .puppetmaster_trial_source_action(witness::Action::AcceptProof)
            .unwrap());
        assert_eq!(h.state.puppetmaster_trial.proof.cycle(), 2);
        assert_eq!(h.state.inventory.count(acquisition::TESTIMONY), 0);
    }
}
