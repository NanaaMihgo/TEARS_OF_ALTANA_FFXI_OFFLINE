//! Host-only content admission. Experiment homes have strict checked support;
//! a missing floor/occupied home never falls back to the old N6 spawn ring.
use super::*;
use crate::windurst_experiment::{Capability, HOMES, INNER_SCENE};
use crate::{
    nation_events as ne,
    other_nations::Nation,
    windurst_experiment::{self as experiment, Examination, Phase},
};

#[derive(Clone, Copy, Debug)]
enum Action {
    Briefing,
    Gate,
    Examine(u8),
    Report,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Pending {
    action: Action,
    actor: u32,
    home: Vec3,
    scene: u64,
    population: u64,
    generation: u64,
    nations: crate::other_nations::State,
    experiment: experiment::State,
    cue: ne::Cue,
}

fn current_stage(state: &State) -> Option<u8> {
    let p = state.other_nations.progress(Nation::Windurst);
    (state.other_nations.nation() == Some(Nation::Windurst) && p.rank() == 0 && p.active())
        .then_some(p.stage())
}
fn page(state: &mut State, actor: u32, text: &str) {
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![text.into()];
    }
}
fn emit(state: &mut State, actor: u32, cue: ne::Cue, action: Option<Action>, text: &str) -> bool {
    let (Some(area), Some(npc)) = (
        state.area.as_ref(),
        state.npcs.iter().find(|n| n.id == actor),
    ) else {
        return false;
    };
    if area.binding().area_ordinal != cue.zone {
        return false;
    }
    if let Some(action) = action {
        state.windurst_experiment_pending = Some(Pending {
            action,
            actor,
            home: npc.position,
            scene: area.binding().scene,
            population: area.identity(),
            generation: state.windurst_experiment_generation,
            nations: state.other_nations,
            experiment: state.windurst_experiment,
            cue,
        });
        state.mission_pending = Some(cue);
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::MissionCue {
            nation: cue.nation,
            rank: cue.rank,
            step: cue.step,
            npc: actor,
            advances: cue.advances,
        },
    );
    page(state, actor, text);
    true
}
/// Intercepts only the capability's1-1 actors/current stages. Static prop
/// lifetime is this authority generation; restore drops every pending request.
pub(super) fn talk(state: &mut State, actor: u32) -> Option<bool> {
    state.windurst_experiment_capability?;
    let prop = actor == experiment::GATE || experiment::gizmo_index(actor).is_some();
    let stage = current_stage(state);
    let contact = actor == ne::HAKKURU_RINKURU.id && stage.is_some_and(|s| s <= 2);
    if !prop && !contact {
        return None;
    }
    // Already-met legacy objectives remain grandfathered, without an item.
    if contact && stage == Some(2) && !state.windurst_experiment.used() {
        return None;
    }
    if state.mission_pending.is_some() {
        page(state, actor, "Finish the current mission scene first.");
        return Some(true);
    }
    if !stage.is_some_and(|s| s <= 2) {
        page(
            state,
            actor,
            "The experiment requires a current Windurst1-1 briefing.",
        );
        return Some(true);
    }
    state.windurst_experiment.adopt(state.other_nations);
    if state
        .windurst_experiment
        .validate(state.other_nations, &state.key_items)
        .is_err()
    {
        return Some(false);
    }
    if contact {
        if stage == Some(0) {
            return Some(emit(
                state,
                actor,
                ne::talk_cue(Nation::Windurst, 1, true, 0, actor)?,
                Some(Action::Briefing),
                "Hear the Orastery briefing.",
            ));
        }
        if stage == Some(2) {
            return Some(emit(
                state,
                actor,
                ne::talk_cue(Nation::Windurst, 1, true, 2, actor)?,
                Some(Action::Report),
                "Return the cracked Mana Orb.",
            ));
        }
        return Some(emit(
            state,
            actor,
            ne::talk_cue(Nation::Windurst, 1, true, 1, actor)?,
            None,
            "Complete the experiment in the eastern Horutoto tower.",
        ));
    }
    if stage != Some(1) {
        page(
            state,
            actor,
            "Return to the Orastery for your current instructions.",
        );
        return Some(true);
    }
    if actor == experiment::GATE {
        if state.windurst_experiment.phase() == Phase::Required {
            return Some(emit(
                state,
                actor,
                experiment::cue(actor, false)?,
                Some(Action::Gate),
                "Conduct the Horutoto experiment.",
            ));
        }
        page(
            state,
            actor,
            "Examine the six ancient magical gizmos for the broken orb.",
        );
        return Some(true);
    }
    let index = experiment::gizmo_index(actor)?;
    if state.windurst_experiment.phase() != Phase::Searching {
        page(
            state,
            actor,
            "Conduct the experiment at the magical gate first.",
        );
        return Some(true);
    }
    if state.windurst_experiment.examined() & (1 << index) != 0 {
        // Owned192/7235 supplies the repeat meaning; wording is authored.
        page(
            state,
            actor,
            "You have already examined this magical gizmo.",
        );
        return Some(true);
    }
    let selected = state.windurst_experiment.selected() == Some(index);
    Some(emit(
        state,
        actor,
        experiment::cue(actor, selected)?,
        Some(Action::Examine(index)),
        "Examine the Mana Orb receptacle.",
    ))
}
pub(super) fn result(state: &mut State, played: bool) -> Option<bool> {
    let pending = state.windurst_experiment_pending.take()?;
    let named = state.mission_pending.take();
    // Where the examination was made. The scene's own end (the host's
    // event-end placement, which precedes this result) may leave the player
    // at its kept end pose, some metres from the actor: the gate's scene
    // ends ten metres down the hall. A player standing exactly there is
    // judged from the pose the scene began at.
    let stood = state
        .event_placement
        .filter(|r| {
            r.zone == pending.cue.zone
                && r.event == pending.cue.event
                && r.after().0.distance(state.player.position) < 0.05
        })
        .map_or(state.player.position, |r| r.before.0);
    let context = played
        && named == Some(pending.cue)
        && state.windurst_experiment_capability.is_some()
        && state.windurst_experiment_generation == pending.generation
        && state.other_nations == pending.nations
        && state.windurst_experiment == pending.experiment
        && state.health.hp > 0
        && !state.player.motion.airborne()
        && !state.battle_group.active()
        && !state.practice.is_some_and(|r| r.active())
        && state.area.as_ref().is_some_and(|a| {
            a.binding().scene == pending.scene && a.identity() == pending.population
        })
        && state.npcs.iter().any(|n| {
            n.id == pending.actor
                && n.position.distance(pending.home) < 0.001
                && n.position.distance(stood) <= crate::lsb_npcs::talk_reach(n.id, n.position)
                && state
                    .collision
                    .segment_hit(stood + Vec3::Y, n.position + Vec3::Y)
                    .is_none()
        });
    if !context
        || state
            .windurst_experiment
            .validate(state.other_nations, &state.key_items)
            .is_err()
    {
        return Some(false);
    }
    match pending.action {
        Action::Briefing => Some(super::nation_event_actions::perform(
            state,
            Nation::Windurst,
        )),
        Action::Gate => {
            // Explicit engine policy. A successful Gate scene selects once
            // using the current host clock, without consuming combat RNG.
            let selected = (state.clock.ticks() % u64::from(experiment::GIZMOS)) as u8;
            Some(
                state
                    .windurst_experiment
                    .begin_search(state.other_nations, selected),
            )
        }
        Action::Examine(index) => {
            let mut next = state.windurst_experiment;
            let mut nations = state.other_nations;
            let mut keys = state.key_items;
            let Ok(outcome) = next.examine(&mut nations, &mut keys, index) else {
                return Some(false);
            };
            state.windurst_experiment = next;
            state.other_nations = nations;
            state.key_items = keys;
            if outcome == Examination::Obtained {
                step(state, 2);
            }
            page(
                state,
                pending.actor,
                if outcome == Examination::Obtained {
                    "Obtained the cracked Mana Orb. Return it to the Orastery."
                } else {
                    "This Mana Orb is not broken."
                },
            );
            Some(true)
        }
        Action::Report => {
            let mut next = state.windurst_experiment;
            let mut nations = state.other_nations;
            let mut keys = state.key_items;
            let Ok(true) = next.report(&mut nations, &mut keys) else {
                return Some(false);
            };
            state.windurst_experiment = next;
            state.other_nations = nations;
            state.key_items = keys;
            step(state, 3);
            Some(true)
        }
    }
}
fn step(state: &mut State, step: u8) {
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::MissionStep {
            nation: Nation::Windurst,
            rank: 1,
            step,
        },
    );
}
pub(super) fn refresh_pages(state: &mut State) {
    if state.windurst_experiment_capability.is_none() {
        return;
    }
    for (id, _) in HOMES {
        let text = match (
            current_stage(state),
            state.windurst_experiment.phase(),
            id == experiment::GATE,
        ) {
            (Some(1), Phase::Required, true) => "Conduct the Horutoto experiment.",
            (Some(1), Phase::Searching, true) => {
                "Examine the six ancient magical gizmos for the broken orb."
            }
            (Some(1), Phase::Searching, false) => "Examine the Mana Orb receptacle.",
            (Some(2), _, _) => "Return the cracked Mana Orb to the Orastery.",
            _ => "The experiment requires a current Windurst1-1 briefing.",
        };
        page(state, id, text);
    }
}

impl Authority {
    pub fn configure_windurst_experiment(
        &mut self,
        capability: Option<Capability>,
    ) -> Result<(), String> {
        self.state
            .windurst_experiment
            .require_capability(capability.is_some())?;
        if self.state.windurst_experiment_capability.is_some()
            && self.state.windurst_experiment_capability != capability
        {
            return Err("A loaded Horutoto capability cannot change identity or disappear".into());
        }
        let generation =
            if capability.is_some() && self.state.windurst_experiment_capability.is_none() {
                self.state
                    .windurst_experiment_generation
                    .checked_add(1)
                    .ok_or("Horutoto actor generation exhausted")?
            } else {
                self.state.windurst_experiment_generation
            };
        let mut npcs = self.state.npcs.clone();
        if let Some(capability) = capability {
            let area = self
                .state
                .area
                .as_deref()
                .ok_or("Horutoto capability requires a scene-bound authority")?;
            capability.validate_area(area)?;
            if area.binding().scene == INNER_SCENE {
                for (id, home) in HOMES {
                    let home = Vec3::from_array(home);
                    if !self
                        .state
                        .collision
                        .ground(home.xz(), home.y + 0.02)
                        .is_some_and(|g| (g.height - home.y).abs() < 0.02)
                        || !self.state.collision.can_stand(home, 0.3)
                        || area.actors().iter().any(|a| {
                            BodyObstacle {
                                feet: area.standing(a),
                                radius: a.radius,
                                height: a.height,
                            }
                            .blocks(home)
                        })
                        || npcs
                            .iter()
                            .any(|n| n.id != id && n.position.distance(home) < 0.6)
                    {
                        return Err(format!("Horutoto actor {id:#010x} lacks its exact clear grounded home; no spawn fallback"));
                    }
                    if let Some(existing) = npcs.iter().find(|n| n.id == id) {
                        if existing.position.distance(home) > 0.02 {
                            return Err(
                                "Horutoto actor identity already occupies another home".into()
                            );
                        }
                    } else {
                        npcs.push(Npc {
                            id,
                            name: if id == crate::windurst_experiment::GATE {
                                "Gate: Magical Gizmo"
                            } else {
                                "Ancient Magical Gizmo"
                            }
                            .into(),
                            position: home,
                            pages: vec![
                                "The experiment requires a current Windurst1-1 briefing.".into()
                            ],
                        });
                    }
                }
            }
        }
        self.state.npcs = npcs;
        self.state.windurst_experiment_generation = generation;
        self.state.windurst_experiment_capability = capability;
        refresh_pages(&mut self.state);
        Ok(())
    }
}

pub(super) fn blocks_stand_in_arrival(state: &State) -> bool {
    let p = state
        .other_nations
        .progress(crate::other_nations::Nation::Windurst);
    (state.windurst_experiment_capability.is_some() || state.windurst_experiment.used())
        && state.other_nations.nation() == Some(crate::other_nations::Nation::Windurst)
        && p.rank() == 0
        && p.active()
        && p.stage() == 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        area::{Binding, Definition},
        other_nations::Nation,
        windurst_experiment::{State as Experiment, EAST_SCENE},
    };
    fn area(scene: u64, ordinal: u16, spawn: Vec3) -> Definition {
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: ordinal,
                entity_slot: 1,
                entity_source: 2,
                area_source: 3,
            },
            vec![],
            spawn,
        )
        .unwrap()
    }
    fn areas() -> [Definition; 2] {
        [
            area(EAST_SCENE, 116, Vec3::ZERO),
            area(INNER_SCENE, 192, Vec3::new(402.5, 16., 180.)),
        ]
    }
    fn tile(p: Vec3, radius: f32) -> [[[f32; 3]; 3]; 2] {
        let [x, y, z] = p.to_array();
        [
            [
                [x - radius, y, z - radius],
                [x + radius, y, z + radius],
                [x + radius, y, z - radius],
            ],
            [
                [x - radius, y, z - radius],
                [x - radius, y, z + radius],
                [x + radius, y, z + radius],
            ],
        ]
    }
    fn inner(missing: Option<u32>) -> Authority {
        let a = areas()[1].clone();
        let triangles = HOMES
            .into_iter()
            .filter(|(id, _)| Some(*id) != missing)
            .flat_map(|(_, p)| tile(Vec3::from_array(p), 1.5))
            .chain(tile(a.spawn().unwrap(), 5.));
        Authority::new_area(
            CollisionWorld::new(triangles),
            a.spawn().unwrap().xz(),
            INNER_SCENE,
            std::sync::Arc::new(a),
        )
        .unwrap()
    }
    fn accepted_one() -> crate::other_nations::State {
        let mut p = crate::other_nations::State::default();
        p.adopt(Nation::Windurst).unwrap();
        assert!(p.accept(Nation::Windurst));
        assert!(p.perform_step(Nation::Windurst).is_some());
        p
    }
    fn send(h: &mut Authority, command: Command) -> bool {
        h.receive(
            &Request {
                sequence: h.next_sequence(),
                command,
            }
            .encode()
            .unwrap(),
        )
        .unwrap()
    }
    /// Analytical fixture positioning only. Production acceptance must walk
    /// these approaches; these tests cover the public Interact/result gates.
    fn approach(h: &mut Authority, actor: u32) {
        send(h, Command::CloseDialogue);
        let home = h
            .state
            .npcs
            .iter()
            .find(|n| n.id == actor)
            .unwrap()
            .position;
        let mut cp = h.checkpoint();
        cp.position = home + Vec3::X * 0.8;
        h.restore(cp).unwrap();
    }
    fn required_inner() -> Authority {
        let mut h = inner(None);
        h.configure_windurst_experiment(Some(Capability::from_populations(&areas()).unwrap()))
            .unwrap();
        let mut cp = h.checkpoint();
        cp.other_nations = accepted_one();
        let nations = cp.other_nations;
        cp.windurst_experiment.adopt(nations);
        h.restore(cp).unwrap();
        h
    }
    fn start_search(h: &mut Authority) {
        approach(h, experiment::GATE);
        assert!(send(h, Command::Interact));
        assert!(send(
            h,
            Command::MissionEventResult {
                played: true,
                work: 31
            }
        ));
        assert_eq!(h.state.windurst_experiment.phase(), Phase::Searching);
    }
    /// The gate's scene ends ten metres down the hall, and the host places
    /// the player there before the result arrives. The result is judged
    /// from where the scene began; a player who is merely far away (no
    /// placement for this scene) is still refused.
    #[test]
    fn windurst_experiment_result_follows_the_scenes_own_end_placement() {
        use crate::event_placement::{Outcome, Report};
        let placed = |h: &mut Authority, report: bool| {
            approach(h, experiment::GATE);
            assert!(send(h, Command::Interact));
            let before = h.state.player.position;
            let after = before + Vec3::new(0., 0., -10.8);
            h.state.player.position = after;
            h.state.event_placement = report.then_some(Report {
                serial: 1,
                zone: 192,
                event: 42,
                mode: 0x2013,
                before: (before, 0.),
                outcome: Outcome::Placed {
                    position: after,
                    heading: 0.,
                    snapped: false,
                },
                npcs_committed: 0,
            });
            send(
                h,
                Command::MissionEventResult {
                    played: true,
                    work: 31,
                },
            )
        };
        let mut h = required_inner();
        assert!(!placed(&mut h, false), "far away without a placement");
        assert_eq!(h.state.windurst_experiment.phase(), Phase::Required);
        let mut h = required_inner();
        assert!(placed(&mut h, true));
        assert_eq!(h.state.windurst_experiment.phase(), Phase::Searching);
        // Another scene's placement does not vouch for this one.
        let mut h = required_inner();
        approach(&mut h, experiment::GATE);
        assert!(send(&mut h, Command::Interact));
        let before = h.state.player.position;
        h.state.player.position = before + Vec3::new(0., 0., -10.8);
        h.state.event_placement = Some(Report {
            serial: 1,
            zone: 192,
            event: 49,
            mode: 0x2013,
            before: (before, 0.),
            outcome: Outcome::Placed {
                position: h.state.player.position,
                heading: 0.,
                snapped: false,
            },
            npcs_committed: 0,
        });
        assert!(!send(
            &mut h,
            Command::MissionEventResult {
                played: true,
                work: 31
            }
        ));
    }
    #[test]
    fn windurst_experiment_gate_requires_played_scene_and_cannot_reroll_or_trust_work() {
        let mut h = required_inner();
        approach(&mut h, experiment::GATE);
        let before = h.checkpoint();
        assert!(send(&mut h, Command::Interact));
        let cue = h.state.mission_pending.unwrap();
        assert_eq!((cue.zone, cue.event, cue.advances), (192, 42, false));
        assert!(!send(
            &mut h,
            Command::MissionEventResult {
                played: false,
                work: 0
            }
        ));
        assert_eq!(h.checkpoint(), before);
        assert!(h.state.mission_pending.is_none());
        send(&mut h, Command::CloseDialogue);
        assert!(send(&mut h, Command::Interact));
        assert!(send(
            &mut h,
            Command::MissionEventResult {
                played: true,
                work: 31
            }
        ));
        let after = h.checkpoint();
        let mut expected = before;
        expected.windurst_experiment = after.windurst_experiment;
        assert_eq!(after, expected);
        assert!(!send(
            &mut h,
            Command::MissionEventResult {
                played: true,
                work: 0
            }
        ));
        send(&mut h, Command::CloseDialogue);
        assert!(send(&mut h, Command::Interact));
        assert!(h.state.mission_pending.is_none());
        assert_eq!(h.checkpoint(), after);
    }
    #[test]
    fn windurst_experiment_ordinary_examine_cancel_intact_repeat_and_exact_key_are_atomic() {
        let mut h = required_inner();
        start_search(&mut h);
        let selected = h.state.windurst_experiment.selected().unwrap();
        let wrong = (selected + 1) % experiment::GIZMOS;
        approach(&mut h, experiment::ANCIENT_BASE + u32::from(wrong));
        let before = h.checkpoint();
        assert!(send(&mut h, Command::Interact));
        assert_eq!(
            h.state.mission_pending.unwrap().event,
            48 + u16::from(wrong) * 2
        );
        assert!(!send(
            &mut h,
            Command::MissionEventResult {
                played: false,
                work: 0
            }
        ));
        assert_eq!(h.checkpoint(), before);
        send(&mut h, Command::CloseDialogue);
        assert!(send(&mut h, Command::Interact));
        assert!(send(
            &mut h,
            Command::MissionEventResult {
                played: true,
                work: i32::MIN
            }
        ));
        assert_eq!(h.state.windurst_experiment.examined(), 1 << wrong);
        assert!(!h
            .state
            .key_items
            .has(crate::key_items::KeyItem::CrackedManaOrb));
        let intact = h.checkpoint();
        send(&mut h, Command::CloseDialogue);
        assert!(send(&mut h, Command::Interact));
        assert!(h.state.mission_pending.is_none());
        assert_eq!(h.checkpoint(), intact);
        approach(&mut h, experiment::ANCIENT_BASE + u32::from(selected));
        let before = h.checkpoint();
        assert!(send(&mut h, Command::Interact));
        assert_eq!(
            h.state.mission_pending.unwrap().event,
            49 + u16::from(selected) * 2
        );
        assert!(send(
            &mut h,
            Command::MissionEventResult {
                played: true,
                work: 31
            }
        ));
        assert_eq!(h.state.other_nations.progress(Nation::Windurst).stage(), 2);
        assert!(h
            .state
            .key_items
            .has(crate::key_items::KeyItem::CrackedManaOrb));
        let after = h.checkpoint();
        let mut expected = before;
        expected.other_nations = after.other_nations;
        expected.key_items = after.key_items;
        expected.windurst_experiment = after.windurst_experiment;
        assert_eq!(
            after, expected,
            "no XP/gil/inventory/health reward is implied"
        );
        assert!(!send(
            &mut h,
            Command::MissionEventResult {
                played: true,
                work: 0
            }
        ));
        assert_eq!(h.checkpoint(), after);
    }
    #[test]
    fn windurst_experiment_pending_actor_and_restore_generation_cannot_be_reused() {
        let mut h = required_inner();
        approach(&mut h, experiment::GATE);
        assert!(send(&mut h, Command::Interact));
        let saved = h.checkpoint();
        let generation = h.state.windurst_experiment_generation;
        h.restore(saved.clone()).unwrap();
        assert!(h.state.windurst_experiment_generation > generation);
        assert!(h.state.mission_pending.is_none());
        assert!(!send(
            &mut h,
            Command::MissionEventResult {
                played: true,
                work: 0
            }
        ));
        assert_eq!(h.checkpoint(), saved);
        send(&mut h, Command::CloseDialogue);
        assert!(send(&mut h, Command::Interact));
        h.state
            .npcs
            .iter_mut()
            .find(|n| n.id == experiment::GATE)
            .unwrap()
            .position += Vec3::X;
        assert!(!send(
            &mut h,
            Command::MissionEventResult {
                played: true,
                work: 0
            }
        ));
        assert_eq!(h.checkpoint(), saved);
    }
    fn port() -> Authority {
        let a = Definition::new_with_spawn(
            Binding {
                scene: 0x6fe1_62dd_b570_a3c9,
                area_ordinal: 240,
                entity_slot: 1,
                entity_source: 2,
                area_source: 3,
            },
            vec![crate::area::Actor {
                id: ne::HAKKURU_RINKURU.id,
                source_row: 1,
                name: "Hakkuru-Rinkuru".into(),
                home: Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: crate::area::Role::Interactable,
            }],
            Vec3::X * 3.,
        )
        .unwrap();
        let mut h = Authority::new_area(
            CollisionWorld::new(tile(Vec3::ZERO, 200.)),
            Vec2::ZERO,
            a.binding().scene,
            std::sync::Arc::new(a),
        )
        .unwrap();
        h.configure_windurst_experiment(Some(Capability::from_populations(&areas()).unwrap()))
            .unwrap();
        h
    }
    #[test]
    fn windurst_experiment_briefing_and_report_wait_for_scene_and_preserve_legacy_met_objective() {
        let mut h = port();
        let mut cp = h.checkpoint();
        cp.other_nations.adopt(Nation::Windurst).unwrap();
        cp.other_nations.accept(Nation::Windurst);
        let n = cp.other_nations;
        cp.windurst_experiment.adopt(n);
        h.restore(cp).unwrap();
        approach(&mut h, ne::HAKKURU_RINKURU.id);
        let before = h.checkpoint();
        assert!(send(&mut h, Command::Interact));
        assert_eq!(h.state.mission_pending.unwrap().event, 90);
        assert!(!send(
            &mut h,
            Command::MissionEventResult {
                played: false,
                work: 0
            }
        ));
        assert_eq!(h.checkpoint(), before);
        send(&mut h, Command::CloseDialogue);
        assert!(send(&mut h, Command::Interact));
        assert!(send(
            &mut h,
            Command::MissionEventResult {
                played: true,
                work: 31
            }
        ));
        assert_eq!(h.state.other_nations.progress(Nation::Windurst).stage(), 1);
        send(&mut h, Command::CloseDialogue);
        assert!(send(&mut h, Command::Interact));
        assert!(
            h.state.mission_pending.is_none(),
            "without orb only reminder93 is emitted"
        );
        let mut cp = h.checkpoint();
        let mut ex = cp.windurst_experiment;
        let mut n = cp.other_nations;
        let mut k = cp.key_items;
        assert!(ex.begin_search(n, 2));
        assert_eq!(
            ex.examine(&mut n, &mut k, 2).unwrap(),
            Examination::Obtained
        );
        cp.windurst_experiment = ex;
        cp.other_nations = n;
        cp.key_items = k;
        h.restore(cp).unwrap();
        approach(&mut h, ne::HAKKURU_RINKURU.id);
        let before = h.checkpoint();
        assert!(send(&mut h, Command::Interact));
        assert_eq!(h.state.mission_pending.unwrap().event, 94);
        assert!(!send(
            &mut h,
            Command::MissionEventResult {
                played: false,
                work: 0
            }
        ));
        assert_eq!(h.checkpoint(), before);
        send(&mut h, Command::CloseDialogue);
        assert!(send(&mut h, Command::Interact));
        assert!(send(
            &mut h,
            Command::MissionEventResult {
                played: true,
                work: 31
            }
        ));
        let after = h.checkpoint();
        let mut expected = before;
        expected.windurst_experiment = after.windurst_experiment;
        expected.other_nations = after.other_nations;
        expected.key_items = after.key_items;
        assert_eq!(after, expected);
        assert_eq!(after.other_nations.progress(Nation::Windurst).stage(), 3);
        assert!(!after
            .key_items
            .has(crate::key_items::KeyItem::CrackedManaOrb));
        assert!(!send(
            &mut h,
            Command::MissionEventResult {
                played: true,
                work: 0
            }
        ));
        assert_eq!(h.checkpoint(), after);
        let mut legacy = port();
        let mut cp = legacy.checkpoint();
        cp.other_nations = accepted_one();
        cp.other_nations.perform_step(Nation::Windurst);
        legacy.restore(cp).unwrap();
        approach(&mut legacy, ne::HAKKURU_RINKURU.id);
        assert!(send(&mut legacy, Command::Interact));
        assert_eq!(
            legacy
                .state
                .other_nations
                .progress(Nation::Windurst)
                .stage(),
            3
        );
        assert!(!legacy.state.windurst_experiment.used());
        assert!(!legacy
            .state
            .key_items
            .has(crate::key_items::KeyItem::CrackedManaOrb));
    }
    #[test]
    fn windurst_experiment_actor_homes_are_strict_grounded_and_missing_floor_is_atomic() {
        let cap = Capability::from_populations(&areas()).unwrap();
        let mut h = inner(None);
        h.configure_windurst_experiment(Some(cap)).unwrap();
        for (id, p) in HOMES {
            assert_eq!(
                h.state.npcs.iter().find(|n| n.id == id).unwrap().position,
                Vec3::from_array(p)
            );
        }
        let mut missing = inner(Some(crate::windurst_experiment::ANCIENT_BASE + 2));
        let before = missing.checkpoint();
        let npcs = missing
            .state
            .npcs
            .iter()
            .map(|n| (n.id, n.position))
            .collect::<Vec<_>>();
        assert!(missing.configure_windurst_experiment(Some(cap)).is_err());
        assert_eq!(missing.checkpoint(), before);
        assert_eq!(
            missing
                .state
                .npcs
                .iter()
                .map(|n| (n.id, n.position))
                .collect::<Vec<_>>(),
            npcs
        );
        assert_eq!(missing.state.windurst_experiment_capability, None);
    }
    #[test]
    fn windurst_experiment_gizmos_are_object_markers_only_in_the_exact_inner_scene() {
        let a = areas()[1].clone();
        let wrong_scene = area(INNER_SCENE ^ 1, 192, a.spawn().unwrap());
        let wrong_zone = area(INNER_SCENE, 194, a.spawn().unwrap());
        for (id, _) in HOMES {
            assert_eq!(
                crate::session_actors::presentation_kind(Some(&a), id),
                Some(crate::session_actors::SessionKind::Object)
            );
            assert_eq!(
                crate::session_actors::presentation_kind(Some(&wrong_scene), id),
                None
            );
            assert_eq!(
                crate::session_actors::presentation_kind(Some(&wrong_zone), id),
                None
            );
        }
    }
    #[test]
    fn windurst_experiment_used_checkpoint_requires_capability_and_cannot_erase_history() {
        let mut h = inner(None);
        let mut used = h.checkpoint();
        used.other_nations = accepted_one();
        let p = used.other_nations;
        used.windurst_experiment.adopt(p);
        let initial = h.checkpoint();
        assert!(h.restore(used.clone()).is_err());
        assert_eq!(h.checkpoint(), initial);
        h.configure_windurst_experiment(Some(Capability::from_populations(&areas()).unwrap()))
            .unwrap();
        h.restore(used).unwrap();
        let before = h.checkpoint();
        let mut erased = before.clone();
        erased.windurst_experiment = Experiment::default();
        assert!(h.restore(erased).is_err());
        assert_eq!(h.checkpoint(), before);
        assert!(h.configure_windurst_experiment(None).is_err());
    }
    #[test]
    fn windurst_experiment_checked_capability_blocks_arrival_even_before_legacy_adoption() {
        let a = areas()[0].clone();
        let make = || {
            Authority::new_area(
                CollisionWorld::new(tile(Vec3::ZERO, 10.)),
                Vec2::ZERO,
                EAST_SCENE,
                std::sync::Arc::new(a.clone()),
            )
            .unwrap()
        };
        let mut legacy = make();
        let mut cp = legacy.checkpoint();
        cp.other_nations = accepted_one();
        legacy.restore(cp.clone()).unwrap();
        assert_eq!(
            legacy
                .state
                .other_nations
                .progress(Nation::Windurst)
                .stage(),
            2,
            "unchanged legacy arrival policy"
        );
        let mut current = make();
        current
            .configure_windurst_experiment(Some(Capability::from_populations(&areas()).unwrap()))
            .unwrap();
        current.restore(cp).unwrap();
        assert_eq!(
            current
                .state
                .other_nations
                .progress(Nation::Windurst)
                .stage(),
            1
        );
        assert!(!current.state.windurst_experiment.used());
        let nations = current.state.other_nations;
        current.state.windurst_experiment.adopt(nations);
        let before = current.checkpoint();
        assert!(!super::super::nation_event_actions::arrive(
            &mut current.state
        ));
        assert_eq!(current.checkpoint(), before);
    }
}
