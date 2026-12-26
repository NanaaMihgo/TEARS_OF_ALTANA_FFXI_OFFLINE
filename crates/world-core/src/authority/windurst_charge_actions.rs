//! Trusted admission and receipt-bound Windurst1-2 actor transactions.
//! Admission grants no items; completed current scenes publish atomic progress.
use super::*;

use crate::{
    nation_events as ne,
    other_nations::{Nation, Performed},
    windurst_charge::{self as orb, Access, Phase},
};
use std::sync::atomic::{AtomicU64, Ordering};

// Process-wide attempt identity: a recreated destination/Continue authority
// cannot reuse a receipt retained by an older viewer request. Never serialized.
static NEXT_RECEIPT: AtomicU64 = AtomicU64::new(1);
#[derive(Clone, Copy, Debug)]
enum Action {
    Briefing,
    Access,
    Deposit(u8),
    Charge,
    Retrieve(u8),
    Report,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Pending {
    receipt: u64,
    action: Action,
    actor: u32,
    home: Vec3,
    scene: u64,
    population: u64,
    generation: u64,
    nations: crate::other_nations::State,
    progress: orb::State,
    keys: crate::key_items::KeyItems,
    cue: ne::Cue,
}
impl State {
    pub fn windurst_charge_receipt(&self, cue: ne::Cue) -> Option<u64> {
        self.windurst_charge_pending
            .filter(|p| p.cue == cue && self.mission_pending == Some(cue))
            .map(|p| p.receipt)
    }
}
fn stage(state: &State) -> Option<u8> {
    let p = state.other_nations.progress(Nation::Windurst);
    (state.other_nations.nation() == Some(Nation::Windurst) && p.rank() == 0 && p.active())
        .then_some(p.stage())
}
fn page(state: &mut State, actor: u32, text: &str) {
    if let Some(n) = state.npcs.iter_mut().find(|n| n.id == actor) {
        n.pages = vec![text.into()];
    }
}
fn emit(state: &mut State, actor: u32, cue: ne::Cue, action: Action, text: &str) -> bool {
    let (Some(area), Some(npc)) = (
        state.area.as_ref(),
        state.npcs.iter().find(|n| n.id == actor),
    ) else {
        return false;
    };
    let scene = if actor == ne::APURURU.id {
        orb::WOODS_SCENE
    } else if actor == orb::PORE_OHRE {
        orb::EAST_SCENE
    } else {
        orb::OUTER_SCENE
    };
    if area.binding().scene != scene || area.binding().area_ordinal != cue.zone {
        return false;
    }
    let Ok(receipt) =
        NEXT_RECEIPT.try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_add(1))
    else {
        return false;
    };
    state.windurst_charge_pending = Some(Pending {
        receipt,
        action,
        actor,
        home: npc.position,
        scene,
        population: area.identity(),
        generation: state.windurst_charge_generation,
        nations: state.other_nations,
        progress: state.windurst_charge,
        keys: state.key_items,
        cue,
    });
    state.mission_pending = Some(cue);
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
pub(super) fn talk(state: &mut State, actor: u32) -> Option<bool> {
    state.windurst_charge_capability?;
    let stage = stage(state);
    let prop = actor == orb::PORE_OHRE || actor == orb::GATE || orb::gizmo_index(actor).is_some();
    let contact = actor == ne::APURURU.id
        && (stage == Some(4) || state.windurst_charge.used() && matches!(stage, Some(5 | 6)));
    if !prop && !contact {
        return None;
    }
    if state.mission_pending.is_some() {
        page(
            state,
            actor,
            "Finish or cancel the current mission scene first.",
        );
        return Some(true);
    }
    if state
        .windurst_charge
        .validate_records(state.other_nations, &state.key_items)
        .is_err()
    {
        return Some(false);
    }
    if contact && stage == Some(4) {
        return Some(emit(
            state,
            actor,
            ne::talk_cue(Nation::Windurst, 1, true, 4, actor)?,
            Action::Briefing,
            "Hear the Manustery briefing.",
        ));
    }
    if !state.windurst_charge.used() {
        page(
            state,
            actor,
            "These receptacles require the Manustery's six-orb briefing.",
        );
        return Some(true);
    }
    if contact {
        if state.windurst_charge.phase() == Phase::Collected {
            return Some(emit(
                state,
                actor,
                ne::talk_cue(Nation::Windurst, 1, true, 6, actor)?,
                Action::Report,
                "Return all six energized Mana Orbs.",
            ));
        }
        page(
            state,
            actor,
            "Place all six orbs, charge them, then retrieve each one from its receptacle.",
        );
        return Some(true);
    }
    let progress = state.windurst_charge;
    let request = if actor == orb::PORE_OHRE
        && progress.phase() == Phase::Placing
        && progress.access() == Access::Unobtained
    {
        Some((
            Action::Access,
            false,
            "Hear Pore-Ohre's instructions and obtain access to the laboratory.",
        ))
    } else if actor == orb::GATE
        && progress.phase() == Phase::Placing
        && progress.placed() == 0x3f
        && progress.access() != Access::Unobtained
    {
        Some((
            Action::Charge,
            false,
            "Use the laboratory access and energize the six deposited orbs.",
        ))
    } else if let Some(i) = orb::gizmo_index(actor) {
        if progress.phase() == Phase::Placing && progress.placed() & (1 << i) == 0 {
            Some((
                Action::Deposit(i),
                false,
                "Place this receptacle's dark Mana Orb.",
            ))
        } else if progress.phase() == Phase::Energized && progress.retrieved() & (1 << i) == 0 {
            Some((
                Action::Retrieve(i),
                true,
                "Retrieve this receptacle's energized Mana Orb.",
            ))
        } else {
            None
        }
    } else {
        None
    };
    if let Some((action, retrieve, text)) = request {
        Some(emit(state, actor, orb::cue(actor, retrieve)?, action, text))
    } else {
        page(
            state,
            actor,
            if progress.phase() == Phase::Collected || progress.phase() == Phase::Reported {
                "All six energized orbs have been retrieved."
            } else if actor == orb::GATE {
                "Place all six dark orbs and obtain Pore-Ohre's laboratory access before charging."
            } else if actor == orb::PORE_OHRE {
                "Place the six dark orbs, activate the back-room gizmo, then retrieve all six."
            } else {
                "This receptacle's current task is already complete."
            },
        );
        Some(true)
    }
}
pub(super) fn result(state: &mut State, receipt: u64, played: bool) -> bool {
    let Some(p) = state
        .windurst_charge_pending
        .filter(|p| p.receipt == receipt)
    else {
        return false;
    };
    state.windurst_charge_pending = None;
    let named = state.mission_pending.take();
    // Where the scene was begun. Its own end (the host's event-end
    // placement, which precedes this result) may leave the player at its
    // kept end pose away from the actor; a player standing exactly there is
    // judged from the pose the scene began at, as in Windurst 1-1.
    let stood = state
        .event_placement
        .filter(|r| {
            r.zone == p.cue.zone
                && r.event == p.cue.event
                && r.after().0.distance(state.player.position) < 0.05
        })
        .map_or(state.player.position, |r| r.before.0);
    let context = played
        && named == Some(p.cue)
        && state.windurst_charge_capability.is_some()
        && state.windurst_charge_generation == p.generation
        && state.other_nations == p.nations
        && state.windurst_charge == p.progress
        && state.key_items == p.keys
        && state.health.hp > 0
        && !state.player.motion.airborne()
        && !state.battle_group.active()
        && !state.practice.is_some_and(|r| r.active())
        && state
            .area
            .as_ref()
            .is_some_and(|a| a.binding().scene == p.scene && a.identity() == p.population)
        && state.npcs.iter().any(|n| {
            n.id == p.actor
                && n.position.distance(p.home) < 0.001
                && n.position.distance(stood) <= crate::lsb_npcs::talk_reach(n.id, n.position)
                && state
                    .collision
                    .segment_hit(stood + Vec3::Y, n.position + Vec3::Y)
                    .is_none()
        });
    if !context {
        return false;
    }
    let mut next = state.windurst_charge;
    let mut nations = state.other_nations;
    let mut keys = state.key_items;
    let transaction = (|| -> Result<Option<u8>, String> {
        next.validate_records(nations, &keys)?;
        let mut step = None;
        let changed = match p.action {
            Action::Briefing => {
                if !next.used() && !next.adopt(nations, true, &keys) {
                    return Err("Orb briefing cannot adopt this history".into());
                }
                if nations.perform_step(Nation::Windurst) != Some(Performed::Advanced)
                    || !keys.grant(crate::key_items::KeyItem::DarkManaOrbs)
                {
                    return Err("Orb briefing stage/key mismatch".into());
                }
                step = Some(5);
                next.briefed_items(nations, &mut keys)?
            }
            Action::Access => next.apply(&mut keys, orb::Action::GrantAccess)?,
            Action::Deposit(i) => next.apply(&mut keys, orb::Action::Deposit(i))?,
            Action::Charge => {
                // Explicit authored consumption point: access and charge
                // commit together only after the current charge scene.
                if next.access() == Access::Held && !next.apply(&mut keys, orb::Action::OpenLab)? {
                    return Err("Missing laboratory charm".into());
                }
                next.apply(&mut keys, orb::Action::Charge)?
            }
            Action::Retrieve(i) => {
                let changed = next.apply(&mut keys, orb::Action::Retrieve(i))?;
                if changed && next.phase() == Phase::Collected {
                    if nations.perform_step(Nation::Windurst) != Some(Performed::Advanced) {
                        return Err("Orb collection stage mismatch".into());
                    }
                    step = Some(6);
                }
                changed
            }
            Action::Report => {
                let changed = next.apply(&mut keys, orb::Action::Report)?;
                if changed {
                    if nations.perform_step(Nation::Windurst) != Some(Performed::Advanced) {
                        return Err("Orb report stage mismatch".into());
                    }
                    step = Some(7);
                }
                changed
            }
        };
        if !changed {
            return Err("Orb transaction no longer eligible".into());
        }
        next.validate_records(nations, &keys)?;
        Ok(step)
    })();
    let Ok(step) = transaction else {
        return false;
    };
    state.windurst_charge = next;
    state.other_nations = nations;
    state.key_items = keys;
    if let Some(step) = step {
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::MissionStep {
                nation: Nation::Windurst,
                rank: 1,
                step,
            },
        );
    }
    refresh_pages(state);
    true
}
pub(super) fn refresh_pages(state: &mut State) {
    if state.windurst_charge_capability.is_none() {
        return;
    }
    for actor in std::iter::once(orb::PORE_OHRE).chain(orb::HOMES.iter().map(|(id, _)| *id)) {
        page(state, actor, "Manustery orb task: place all six, use laboratory access to charge them, then retrieve each orb.");
    }
}

impl Authority {
    pub fn configure_windurst_charge(
        &mut self,
        capability: Option<crate::windurst_charge::Capability>,
    ) -> Result<(), String> {
        self.state
            .windurst_charge
            .require_capability(capability.is_some())?;
        if self.state.windurst_charge_capability.is_some()
            && self.state.windurst_charge_capability != capability
        {
            return Err(
                "A loaded Windurst orb capability cannot change identity or disappear".into(),
            );
        }
        if let Some(capability) = capability {
            let area = self
                .state
                .area
                .as_deref()
                .ok_or("Windurst orb capability requires a scene-bound authority")?;
            capability.validate_area(area)?;
        }
        let mut npcs = self.state.npcs.clone();
        if capability.is_some() {
            let area = self.state.area.as_deref().ok_or("Missing orb area")?;
            let scene = area.binding().scene;
            let homes: Vec<_> = if scene == orb::EAST_SCENE {
                vec![(orb::PORE_OHRE, orb::PORE_HOME)]
            } else if scene == orb::OUTER_SCENE {
                orb::HOMES.to_vec()
            } else if scene == orb::WOODS_SCENE {
                vec![(
                    ne::APURURU.id,
                    ne::APURURU.home.ok_or("Apururu home missing")?,
                )]
            } else {
                vec![]
            };
            for (id, xyz) in homes {
                // Apururu's retail spot, where the area placed her.
                let mut home = (id == ne::APURURU.id)
                    .then(|| crate::lsb_npcs::stand(&self.state.collision, id))
                    .flatten()
                    .unwrap_or(Vec3::from_array(xyz));
                let tolerance = if id == ne::APURURU.id { 0.5 } else { 0.02 };
                let ground = self.state.collision.ground(home.xz(), home.y + tolerance)
                    .filter(|g| (g.height - home.y).abs() <= tolerance)
                    .ok_or_else(|| format!("Windurst orb actor {id:#010x} lacks its supported home; no spawn fallback"))?;
                home.y = ground.height;
                if !self.state.collision.can_stand(home, 0.3)
                    || area.actors().iter().any(|a| {
                        a.id != id
                            && BodyObstacle {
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
                    return Err(format!(
                        "Windurst orb actor {id:#010x} has an obstructed home"
                    ));
                }
                if let Some(npc) = npcs.iter().find(|n| n.id == id) {
                    if npc.position.distance(home) > 0.02 {
                        return Err("Windurst orb actor occupies a different home".into());
                    }
                } else {
                    if id == ne::APURURU.id {
                        return Err("Missing Manustery briefing actor".into());
                    }
                    npcs.push(Npc {
                        id,
                        position: home,
                        name: if id == orb::PORE_OHRE {
                            "Pore-Ohre"
                        } else if id == orb::GATE {
                            "Gate: Magical Gizmo"
                        } else {
                            "Ancient Magical Gizmo"
                        }
                        .into(),
                        pages: vec![],
                    });
                }
            }
        }
        let generation = self
            .state
            .windurst_charge_generation
            .checked_add(1)
            .ok_or("Windurst orb actor generation exhausted")?;
        self.state.npcs = npcs;
        self.state.windurst_charge_generation = generation;
        self.state.windurst_charge_capability = capability;
        refresh_pages(&mut self.state);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        area::{Binding, Definition},
        other_nations::{Nation, State as Nations},
        windurst_charge::{self as orb, Action, Capability},
    };
    fn area(scene: u64, ordinal: u16, source: u64) -> Definition {
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: ordinal,
                entity_slot: 1,
                entity_source: source,
                area_source: 3,
            },
            vec![],
            Vec3::ZERO,
        )
        .unwrap()
    }
    fn areas() -> [Definition; 3] {
        [
            area(orb::EAST_SCENE, 116, 2),
            area(orb::OUTER_SCENE, 194, 2),
            area(orb::WOODS_SCENE, 241, 2),
        ]
    }
    fn tile(p: Vec3, r: f32) -> [[[f32; 3]; 3]; 2] {
        let [x, y, z] = p.to_array();
        [
            [[x - r, y, z - r], [x + r, y, z + r], [x + r, y, z - r]],
            [[x - r, y, z - r], [x - r, y, z + r], [x + r, y, z + r]],
        ]
    }
    fn area_authority(index: usize, enabled: bool) -> Authority {
        let triangles = tile(Vec3::ZERO, 20.)
            .into_iter()
            .chain(tile(Vec3::from_array(orb::PORE_HOME), 3.))
            .chain(
                orb::HOMES
                    .into_iter()
                    .flat_map(|(_, p)| tile(Vec3::from_array(p), 3.)),
            )
            .chain(tile(Vec3::from_array(ne::APURURU.home.unwrap()), 4.));
        let mut a = Authority::new_area(
            CollisionWorld::new(triangles),
            Vec2::ZERO,
            areas()[index].binding().scene,
            std::sync::Arc::new(areas()[index].clone()),
        )
        .unwrap();
        if enabled {
            a.configure_windurst_charge(Some(Capability::from_populations(&areas()).unwrap()))
                .unwrap();
        }
        a
    }
    fn authority(enabled: bool) -> Authority {
        area_authority(0, enabled)
    }
    fn progress(stage: u8) -> Nations {
        let mut n = Nations::default();
        n.adopt(Nation::Windurst).unwrap();
        assert!(n.accept(Nation::Windurst));
        for _ in 0..stage {
            n.perform_step(Nation::Windurst).unwrap();
        }
        n
    }
    fn placing(a: &Authority) -> Checkpoint {
        let mut cp = a.checkpoint();
        let d = cp.data_mut();
        d.other_nations = progress(4);
        assert!(d.windurst_charge.adopt(d.other_nations, true, &d.key_items));
        d.other_nations.perform_step(Nation::Windurst).unwrap();
        d.key_items.grant(crate::key_items::KeyItem::DarkManaOrbs);
        assert!(d
            .windurst_charge
            .briefed_items(d.other_nations, &mut d.key_items)
            .unwrap());
        cp
    }
    #[test]
    fn windurst_charge_restore_requires_bound_capability_and_exact_key_stage_witness() {
        let mut unsupported = authority(false);
        let saved = placing(&unsupported);
        let before = unsupported.checkpoint();
        assert!(unsupported.preflight_restore(saved.clone()).is_err());
        assert!(unsupported.restore(saved.clone()).is_err());
        assert_eq!(unsupported.checkpoint(), before);
        let mut a = authority(true);
        let fresh = a.checkpoint();
        a.preflight_restore(saved.clone()).unwrap();
        assert_eq!(a.checkpoint(), fresh);
        a.restore(saved.clone()).unwrap();
        assert_eq!(a.checkpoint(), saved);
        let mut bad = saved.clone();
        bad.key_items
            .take(crate::key_items::KeyItem::DarkManaOrbFirst);
        assert!(a.restore(bad).is_err());
        let mut bad = saved.clone();
        bad.other_nations.perform_step(Nation::Windurst).unwrap();
        assert!(a.restore(bad).is_err());
        assert!(a.restore(fresh).is_err());
        assert_eq!(a.checkpoint(), saved);
        let mut next = saved;
        let d = next.data_mut();
        d.windurst_charge
            .apply(&mut d.key_items, Action::GrantAccess)
            .unwrap();
        d.windurst_charge
            .apply(&mut d.key_items, Action::Deposit(2))
            .unwrap();
        a.restore(next.clone()).unwrap();
        assert_eq!(a.checkpoint(), next);
        let mut cold = authority(true);
        cold.restore(next.clone()).unwrap();
        assert_eq!(cold.checkpoint(), next);
    }
    #[test]
    fn windurst_charge_capability_is_bound_and_cannot_be_replaced() {
        let mut a = authority(false);
        let before = a.checkpoint();
        let wrong = Capability::from_populations(&[
            area(orb::EAST_SCENE, 116, 99),
            areas()[1].clone(),
            areas()[2].clone(),
        ])
        .unwrap();
        assert!(a.configure_windurst_charge(Some(wrong)).is_err());
        assert_eq!(a.checkpoint(), before);
        assert!(a.state.windurst_charge_capability.is_none());
        let cap = Capability::from_populations(&areas()).unwrap();
        a.configure_windurst_charge(Some(cap)).unwrap();
        a.configure_windurst_charge(Some(cap)).unwrap();
        assert!(a.configure_windurst_charge(Some(wrong)).is_err());
        assert!(a.configure_windurst_charge(None).is_err());
        assert_eq!(a.state.windurst_charge_capability, Some(cap));
        assert_eq!(a.checkpoint(), before);
    }
    #[test]
    fn windurst_charge_missing_final_home_rejects_all_actor_and_capability_changes() {
        let floor = tile(Vec3::ZERO, 20.).into_iter().chain(
            orb::HOMES[..6]
                .iter()
                .flat_map(|(_, home)| tile(Vec3::from_array(*home), 3.)),
        );
        let mut a = Authority::new_area(
            CollisionWorld::new(floor),
            Vec2::ZERO,
            orb::OUTER_SCENE,
            std::sync::Arc::new(areas()[1].clone()),
        )
        .unwrap();
        let before = a.checkpoint();
        let actors = a
            .state
            .npcs
            .iter()
            .map(|n| (n.id, n.position))
            .collect::<Vec<_>>();
        let generation = a.state.windurst_charge_generation;
        assert!(a
            .configure_windurst_charge(Some(Capability::from_populations(&areas()).unwrap()))
            .is_err());
        assert_eq!(a.checkpoint(), before);
        assert_eq!(
            a.state
                .npcs
                .iter()
                .map(|n| (n.id, n.position))
                .collect::<Vec<_>>(),
            actors
        );
        assert_eq!(a.state.windurst_charge_generation, generation);
        assert!(a.state.windurst_charge_capability.is_none());
    }
    #[test]
    fn windurst_charge_legacy_arrival_cannot_bypass_an_adopted_objective() {
        let mut a = authority(true);
        let cp = placing(&a);
        a.restore(cp.clone()).unwrap();
        assert!(!super::super::nation_event_actions::arrive(&mut a.state));
        assert_eq!(a.checkpoint(), cp);
        // Legacy stage5+ history is grandfathered; selecting content alone
        // must not retroactively require six items or rewrite older progress.
        let mut legacy = authority(true);
        let mut old = legacy.checkpoint();
        old.other_nations = progress(5);
        old.key_items.grant(crate::key_items::KeyItem::DarkManaOrbs);
        legacy.restore(old).unwrap();
        // Restore itself performs the ordinary arrival hook once.
        assert!(!super::super::nation_event_actions::arrive(
            &mut legacy.state
        ));
        assert_eq!(
            legacy
                .state
                .other_nations
                .progress(Nation::Windurst)
                .stage(),
            6
        );
        assert!(!legacy.state.windurst_charge.used());
        assert!(legacy
            .state
            .key_items
            .has(crate::key_items::KeyItem::GlowingManaOrbs));
    }
    fn send(a: &mut Authority, command: Command) -> bool {
        a.receive(
            &Request {
                sequence: a.next_sequence(),
                command,
            }
            .encode()
            .unwrap(),
        )
        .unwrap()
    }
    fn begin(a: &mut Authority, actor: u32) -> Option<u64> {
        send(a, Command::CloseDialogue);
        let home = a
            .state
            .npcs
            .iter()
            .find(|n| n.id == actor)
            .unwrap()
            .position;
        let mut cp = a.checkpoint();
        cp.position = home + Vec3::X * 0.8;
        a.restore(cp).unwrap();
        assert!(send(a, Command::Interact));
        a.state
            .mission_pending
            .and_then(|cue| a.state.windurst_charge_receipt(cue))
    }
    fn reply(a: &mut Authority, receipt: u64, played: bool) -> bool {
        send(a, Command::MissionSceneResult { receipt, played })
    }
    fn transfer(source: &Authority, index: usize) -> Authority {
        let mut a = area_authority(index, true);
        let base = a.checkpoint();
        let mut cp = source.checkpoint();
        cp.area_identity = base.area_identity;
        cp.area_combat = base.area_combat;
        cp.area_motion = base.area_motion;
        cp.position = base.position;
        a.restore(cp).unwrap();
        a
    }
    #[test]
    fn windurst_charge_live_interactions_complete_all_six_once_with_bound_receipts() {
        let mut city = area_authority(2, true);
        let mut cp = city.checkpoint();
        cp.other_nations = progress(4);
        city.restore(cp).unwrap();
        let cancelled = begin(&mut city, ne::APURURU.id).unwrap();
        let before = city.checkpoint();
        assert!(!reply(&mut city, cancelled, false));
        assert_eq!(city.checkpoint(), before);
        assert!(!city.state.windurst_charge.used());
        let briefing = begin(&mut city, ne::APURURU.id).unwrap();
        assert_ne!(briefing, cancelled);
        assert!(!reply(&mut city, cancelled, true));
        assert!(!send(
            &mut city,
            Command::MissionEventResult {
                played: true,
                work: 0
            }
        ));
        assert!(reply(&mut city, briefing, true));
        assert_eq!(city.state.windurst_charge.phase(), Phase::Placing);
        for key in orb::DARK_ITEMS {
            assert!(city.state.key_items.has(key));
        }
        assert!(!reply(&mut city, briefing, true));
        assert!(begin(&mut city, ne::APURURU.id).is_none());
        let mut east = transfer(&city, 0);
        assert_eq!(stage(&east.state), Some(5), "arrival cannot energize");
        let access = begin(&mut east, orb::PORE_OHRE).unwrap();
        assert!(reply(&mut east, access, true));
        assert!(east
            .state
            .key_items
            .has(crate::key_items::KeyItem::SoutheasternStarCharm));
        assert!(begin(&mut east, orb::PORE_OHRE).is_none());
        let mut outer = transfer(&east, 1);
        assert!(begin(&mut outer, orb::GATE).is_none());
        for i in [2_u8, 0, 5, 1, 4, 3] {
            let actor = orb::GIZMO_BASE + u32::from(i);
            let receipt = begin(&mut outer, actor).unwrap();
            let before = outer.checkpoint();
            assert!(!reply(&mut outer, receipt, false));
            assert_eq!(outer.checkpoint(), before);
            let current = begin(&mut outer, actor).unwrap();
            assert!(!reply(&mut outer, receipt, true));
            assert!(reply(&mut outer, current, true));
            assert!(!outer.state.key_items.has(orb::DARK_ITEMS[usize::from(i)]));
            assert!(begin(&mut outer, actor).is_none());
            let saved = outer.checkpoint();
            outer = transfer(&outer, 1);
            assert_eq!(outer.state.windurst_charge, saved.windurst_charge);
            assert_eq!(outer.state.key_items, saved.key_items);
        }
        let charge = begin(&mut outer, orb::GATE).unwrap();
        let before = outer.checkpoint();
        assert!(!reply(&mut outer, charge, false));
        assert_eq!(outer.checkpoint(), before);
        let charge = begin(&mut outer, orb::GATE).unwrap();
        assert!(reply(&mut outer, charge, true));
        assert_eq!(outer.state.windurst_charge.phase(), Phase::Energized);
        assert!(!outer
            .state
            .key_items
            .has(crate::key_items::KeyItem::SoutheasternStarCharm));
        assert!(begin(&mut outer, orb::GATE).is_none());
        for i in [4_u8, 5, 0, 3, 1, 2] {
            let actor = orb::GIZMO_BASE + u32::from(i);
            let receipt = begin(&mut outer, actor).unwrap();
            assert!(reply(&mut outer, receipt, true));
            assert!(outer.state.key_items.has(orb::GLOW_ITEMS[usize::from(i)]));
            assert!(!reply(&mut outer, receipt, true));
            assert!(begin(&mut outer, actor).is_none());
        }
        assert_eq!(stage(&outer.state), Some(6));
        let mut city = transfer(&outer, 2);
        let report = begin(&mut city, ne::APURURU.id).unwrap();
        assert_eq!(city.state.mission_pending.unwrap().event, 145);
        assert!(reply(&mut city, report, true));
        assert_eq!(stage(&city.state), Some(7));
        assert_eq!(city.state.windurst_charge.phase(), Phase::Reported);
        assert!(!city.state.key_items.used());
        assert!(!reply(&mut city, report, true));
    }
    /// A scene whose end placement moves the player away is judged from
    /// where it began; merely being far away (no placement for this scene)
    /// is still refused.
    #[test]
    fn windurst_charge_result_follows_the_scenes_own_end_placement() {
        use crate::event_placement::{Outcome, Report};
        let run = |report: Option<u16>| {
            let mut a = authority(true);
            let cp = placing(&a);
            a.restore(cp).unwrap();
            let receipt = begin(&mut a, orb::PORE_OHRE).unwrap();
            let cue = a.state.mission_pending.unwrap();
            let before = a.state.player.position;
            let after = before + Vec3::new(6., 0., 0.);
            a.state.player.position = after;
            a.state.event_placement = report.map(|event| Report {
                serial: 1,
                zone: cue.zone,
                event,
                mode: 0x2013,
                before: (before, 0.),
                outcome: Outcome::Placed {
                    position: after,
                    heading: 0.,
                    snapped: false,
                },
                npcs_committed: 0,
            });
            let done = reply(&mut a, receipt, true);
            (done, cue.event, a.state.windurst_charge.access())
        };
        let (done, event, access) = run(None);
        assert!(!done, "far away without a placement");
        assert_eq!(access, Access::Unobtained);
        let (done, _, access) = run(Some(event));
        assert!(done);
        assert_eq!(access, Access::Held);
        let (done, _, _) = run(Some(event + 1));
        assert!(
            !done,
            "another scene's placement does not vouch for this one"
        );
    }
    #[test]
    fn windurst_charge_pending_restore_cancel_and_actor_change_never_spend_keys() {
        let mut a = authority(true);
        let cp = placing(&a);
        a.restore(cp).unwrap();
        let old = begin(&mut a, orb::PORE_OHRE).unwrap();
        let saved = a.checkpoint();
        a.restore(saved.clone()).unwrap();
        assert!(a.state.mission_pending.is_none());
        assert!(!reply(&mut a, old, true));
        assert_eq!(a.checkpoint(), saved);
        let current = begin(&mut a, orb::PORE_OHRE).unwrap();
        assert_ne!(current, old);
        let before = a.checkpoint();
        a.state
            .npcs
            .iter_mut()
            .find(|n| n.id == orb::PORE_OHRE)
            .unwrap()
            .position
            .x += 0.1;
        assert!(!reply(&mut a, current, true));
        assert_eq!(a.checkpoint(), before);
        let mut cold = transfer(&a, 0);
        let current = begin(&mut cold, orb::PORE_OHRE).unwrap();
        assert!(!reply(&mut cold, old, true));
        assert_eq!(
            cold.state
                .windurst_charge_receipt(cold.state.mission_pending.unwrap()),
            Some(current)
        );
        assert!(reply(&mut cold, current, true));
    }
    #[test]
    fn windurst_charge_receipt_packet_is_canonical_and_does_not_change_legacy_result() {
        for played in [false, true] {
            let r = Request {
                sequence: 42,
                command: Command::MissionSceneResult {
                    receipt: 123456789,
                    played,
                },
            };
            let bytes = r.encode().unwrap();
            assert_eq!(Request::decode(&bytes).unwrap(), r);
            assert_eq!(bytes[9], 253);
            for at in [28, 29, 30, 31] {
                let mut bad = bytes;
                bad[at] = 2;
                assert!(Request::decode(&bad).is_err());
            }
            let mut bad = bytes;
            bad[20..28].fill(0);
            assert!(Request::decode(&bad).is_err());
        }
        let old = Request {
            sequence: 43,
            command: Command::MissionEventResult {
                played: true,
                work: -1,
            },
        };
        assert_eq!(old.encode().unwrap()[9], 252);
        assert_eq!(Request::decode(&old.encode().unwrap()).unwrap(), old);
    }
}
