//! Gate N1: the host side of the owned-event nation missions
//! (`crate::nation_events`). The engine is the server: talking to a mission
//! NPC names the owned event presentation plays (`battle::Kind::MissionCue`,
//! through the cutscene player); a step whose outcome the event decides (a
//! gate guard's accept or mission menu) waits for
//! `Command::MissionEventResult` with zone work 0x1001; any other step is
//! carried out at once. Arrivals and defeats carry out the objective steps.
//! Only the existing `other_nations` record changes (rank, stage, active).
use super::*;
use crate::nation_events::{self as ne, Outcome};

/// The parts of the served rank's collection the bag holds, each once.
fn parts(
    state: &State,
) -> Option<(
    crate::other_nations::Nation,
    u8,
    Vec<crate::inventory::Item>,
)> {
    let (line, p) = state.other_nations.line()?;
    let (first, items) = ne::collection(line.nation, line.rank, p.active(), p.stage())?;
    let held = items
        .iter()
        .filter_map(|id| crate::inventory::Item::decode(u32::from(*id)).ok())
        .filter(|i| state.inventory.count(*i) > 0)
        .collect::<Vec<_>>();
    Some((line.nation, first, held))
}

/// The stage of a collection follows what the bag holds.
pub(super) fn settle_parts(state: &mut State) {
    let Some((nation, first, held)) = parts(state) else {
        return;
    };
    let stage = first + held.len() as u8;
    if state.other_nations.progress(nation).stage() != stage {
        state.other_nations.collect(nation, stage);
        refresh_pages(state);
    }
}

/// Carry out the served nation's next step, logging it and paying the rank's
/// reward when it completes the rank.
pub(super) fn perform(state: &mut State, nation: crate::other_nations::Nation) -> bool {
    let Some((line, progress)) = state
        .other_nations
        .line()
        .filter(|(l, _)| l.nation == nation)
    else {
        return false;
    };
    // A saved stage past the line's end (a valid record from another table
    // revision) has no next step: nothing to carry out.
    let Some(step) = ne::next_step(line, progress.active(), progress.stage()) else {
        return false;
    };
    let step = step as u8;
    let rank = progress.rank() + 1;
    // The step after a collection hands its parts over.
    let mut bag = state.inventory;
    if let Some((_, items)) = ne::collection(nation, rank, progress.active(), progress.stage()) {
        if !matches!(
            line.steps[usize::from(step)].trigger,
            ne::Trigger::Collect { .. }
        ) {
            for id in items {
                let Ok(item) = crate::inventory::Item::decode(u32::from(*id)) else {
                    return false;
                };
                if !bag.remove(item, 1) {
                    return false;
                }
            }
        }
    }
    let mut next = state.other_nations;
    let Some(done) = next.perform_step(nation) else {
        return false;
    };
    // A generic arrival or report cannot bypass an adopted orb objective.
    // Prepare the legacy key delta before publishing any progress or reward;
    // the objective's own transaction must supply matching individual keys.
    let done_step = &line.steps[usize::from(step)];
    let mut keys = state.key_items;
    for k in done_step.take {
        keys.take(*k);
    }
    for k in done_step.grant {
        keys.grant(*k);
    }
    if state.windurst_charge.validate_records(next, &keys).is_err() {
        return false;
    }
    if let crate::other_nations::Performed::Completed(row) = done {
        if !state.wallet.credit(row.gil) {
            return false;
        }
    }
    state.other_nations = next;
    if state.windurst_experiment_capability.is_some() {
        state.windurst_experiment.adopt(next);
    }
    // Gate N2: the key items the step hands over or takes back (a key the
    // character does not hold, e.g. a save from before N2, is skipped).
    state.key_items = keys;
    state.inventory = bag;
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::MissionStep { nation, rank, step },
    );
    if let crate::other_nations::Performed::Completed(row) = done {
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::RegionalReward {
                giver: ne::line(nation, rank)
                    .and_then(|l| l.steps.last())
                    .and_then(|s| match s.trigger {
                        ne::Trigger::Talk(t) => t.first().map(|t| t.npc.id),
                        _ => None,
                    })
                    .unwrap_or(0),
                gil: row.gil,
            },
        );
    }
    true
}

/// Talking to `npc`: the cue of the served rank, if the NPC has one now.
pub(super) fn talk(state: &mut State, npc: u32) -> bool {
    if let Some(result) = super::windurst_charge_actions::talk(state, npc) {
        return result;
    }
    if let Some(result) = super::windurst_experiment_actions::talk(state, npc) {
        return result;
    }
    settle_parts(state);
    let Some((line, progress)) = state.other_nations.line() else {
        return false;
    };
    let Some(cue) = ne::talk_cue(
        line.nation,
        line.rank,
        progress.active(),
        progress.stage(),
        npc,
    ) else {
        return false;
    };
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::MissionCue {
            nation: cue.nation,
            rank: cue.rank,
            step: cue.step,
            npc,
            advances: cue.advances,
        },
    );
    let step = &line.steps[usize::from(cue.step)];
    let page = if !cue.advances {
        step.journal.to_owned()
    } else if cue.outcome == Outcome::Always {
        perform(state, line.nation);
        step.log.to_owned()
    } else {
        state.mission_pending = Some(cue);
        format!("Mission {}: {}. {}", step.mission, step.title, step.journal)
    };
    if let Some(n) = state.npcs.iter_mut().find(|n| n.id == npc) {
        n.pages = vec![page];
    }
    true
}

/// The outcome of the pending event.
pub(super) fn result(state: &mut State, played: bool, work: i32) -> bool {
    if state.windurst_charge_pending.is_some() {
        return false;
    }
    if let Some(result) = super::windurst_experiment_actions::result(state, played) {
        return result;
    }
    let Some(cue) = state.mission_pending.take() else {
        return false;
    };
    // The pending cue must still be the served rank's next step.
    let still = state.other_nations.line().is_some_and(|(line, p)| {
        line.nation == cue.nation
            && line.rank == cue.rank
            && ne::next_step(line, p.active(), p.stage()) == Some(usize::from(cue.step))
    });
    if !still || (played && !cue.outcome.accepts(work)) {
        return false;
    }
    perform(state, cue.nation)
}

/// Arriving in the loaded area carries out an arrival step.
pub(super) fn arrive(state: &mut State) -> bool {
    if super::windurst_experiment_actions::blocks_stand_in_arrival(state) {
        return false;
    }
    let (Some((line, progress)), Some(zone)) = (
        state.other_nations.line(),
        state.area.as_ref().map(|a| a.binding().area_ordinal),
    ) else {
        return false;
    };
    ne::arrival(
        line.nation,
        line.rank,
        progress.active(),
        progress.stage(),
        zone,
    )
    .is_some()
        && perform(state, line.nation)
}

/// A geyser under the player's feet throws them up its ledge
/// (`crate::geysers`), and Cid's device takes its reading there.
pub(super) fn geyser(state: &mut State) {
    use crate::{falling::Motion, geysers};
    let zone = state.area.as_ref().map(|a| a.binding().area_ordinal);
    let Some(zone) = zone else {
        state.geyser = None;
        return;
    };
    if state.geyser.is_none() && !state.player.motion.airborne() {
        let feet = state.player.position;
        if let Some(i) = geysers::under(zone, feet) {
            state.geyser = Some(geysers::Flight::start(i, feet));
            let line = state.other_nations.line().map(|(line, p)| {
                (
                    line.nation,
                    ne::reading(line.nation, line.rank, p.active(), p.stage(), zone),
                )
            });
            if let Some((nation, true)) = line {
                perform(state, nation);
            }
        }
    }
    if let Some(mut flight) = state.geyser.take() {
        let (at, over) = flight.step();
        state.player.position = at;
        state.player.motion = Motion::Falling {
            origin: at,
            velocity: 0.,
            ticks: 0,
        };
        if !over {
            state.geyser = Some(flight);
        }
    }
}

/// Defeating area actor `npc` carries out a defeat step.
pub(super) fn defeat(state: &mut State, npc: u32) -> bool {
    let (Some((line, progress)), Some(area)) = (state.other_nations.line(), state.area.as_ref())
    else {
        return false;
    };
    let Some(name) = area.actor(npc).map(|a| a.name.clone()) else {
        return false;
    };
    let zone = area.binding().area_ordinal;
    // Admitted multi-enemy objectives are atomic: individual kills, including
    // trusted mission-walk notifications, cannot advance the saved stage.
    if ne::encounter(
        line.nation,
        line.rank,
        progress.active(),
        progress.stage(),
        zone,
    )
    .is_some()
    {
        return false;
    }
    // Gate N3: a battlefield step completes on its boss, inside its formation.
    let boss = state.battle_group.active()
        && ne::battlefield_victory(
            line.nation,
            line.rank,
            progress.active(),
            progress.stage(),
            zone,
            npc,
        )
        .is_some();
    (boss
        || ne::defeat(
            line.nation,
            line.rank,
            progress.active(),
            progress.stage(),
            zone,
            &name,
        )
        .is_some())
        && perform(state, line.nation)
}

/// Settle a complete admitted encounter once, before Group retires its bodies.
/// Loss, timeout and partial kills leave the earned objective unchanged.
pub(super) fn finish_battlefield(state: &mut State) -> bool {
    let Some((line, progress)) = state.other_nations.line() else {
        return false;
    };
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    let Some(e) = ne::encounter(
        line.nation,
        line.rank,
        progress.active(),
        progress.stage(),
        zone,
    ) else {
        return false;
    };
    if state.battle_group.formation_id() != Some(e.formation) {
        return false;
    }
    let Ok(primary) = state.formation_focus() else {
        return false;
    };
    let rounds = state.battle_group.rounds(primary);
    let Ok(f) = crate::battle_group::builtin().and_then(|c| c.current(e.formation)) else {
        return false;
    };
    if !f.members.iter().all(|id| {
        rounds
            .iter()
            .flatten()
            .any(|r| r.opponent.npc_id() == *id && r.outcome == crate::practice::Outcome::Won)
    }) {
        return false;
    }
    let mut changed = false;
    for _ in progress.stage()..=e.last_stage {
        if !perform(state, line.nation) {
            break;
        }
        changed = true;
    }
    changed
}

/// Gate N3: the battlefield formation the served rank's next step enters in
/// the loaded area, if it is one: (formation, entrance).
pub(super) fn battlefield(state: &State) -> Option<(u32, u32)> {
    let (line, progress) = state.other_nations.line()?;
    let zone = state.area.as_ref()?.binding().area_ordinal;
    ne::battlefield(
        line.nation,
        line.rank,
        progress.active(),
        progress.stage(),
        zone,
    )
    .map(|(formation, entrance, _)| (formation, entrance))
}

/// Gate N3: whether a saved battlefield formation belongs to the served
/// rank's battlefield step (a Bastok or Windurst character in the shared
/// San d'Oria battlefields).
pub(super) fn owns_formation(
    other_nations: crate::other_nations::State,
    zone: u16,
    formation: Option<u32>,
) -> bool {
    other_nations.line().is_some_and(|(line, progress)| {
        ne::battlefield(
            line.nation,
            line.rank,
            progress.active(),
            progress.stage(),
            zone,
        )
        .is_some_and(|(f, _, _)| Some(f) == formation)
    })
}

/// The talk pages of the owned mission NPCs in the loaded area: the next
/// step's line while the NPC has a cue for the served rank; a placed NPC
/// (not one of the area's population) without a cue has none, so it cannot
/// be talked to.
pub(super) fn refresh_pages(state: &mut State) {
    super::windurst_experiment_actions::refresh_pages(state);
    super::windurst_charge_actions::refresh_pages(state);
    let Some(area) = state.area.clone() else {
        return;
    };
    let line = state.other_nations.line();
    for n in ne::area_npcs(area.binding().area_ordinal) {
        let cue =
            line.and_then(|(l, p)| ne::talk_cue(l.nation, l.rank, p.active(), p.stage(), n.id));
        let mut page = cue.map(|c| {
            let step = &line.unwrap().0.steps[usize::from(c.step)];
            if c.advances {
                format!("Mission {} {}: {}", step.mission, step.title, step.journal)
            } else {
                step.journal.to_owned()
            }
        });
        // Gate N3: a battlefield entrance names the step while it is next.
        if let Some((l, p)) = line {
            if ne::battlefield(
                l.nation,
                l.rank,
                p.active(),
                p.stage(),
                area.binding().area_ordinal,
            )
            .is_some_and(|(_, entrance, _)| entrance == n.id)
            {
                let step = &l.steps[ne::next_step(l, p.active(), p.stage()).unwrap()];
                page = Some(format!(
                    "Mission {} {}: {}",
                    step.mission, step.title, step.journal
                ));
            }
        }
        let placed = area.actor(n.id).is_none();
        if let Some(npc) = state.npcs.iter_mut().find(|x| x.id == n.id) {
            match page {
                Some(page) => npc.pages = vec![page],
                // re806: a mission NPC that is also a Crystal War quest
                // actor (Iron Eater, Fires of Discontent) still answers.
                None if placed
                    && crate::crystal_war::actor(area.binding().area_ordinal, n.id).is_some() =>
                {
                    if npc.pages.is_empty() {
                        npc.pages = vec![crate::lsb_talk::page(&npc.name)];
                    }
                }
                None if placed => npc.pages.clear(),
                None => {}
            }
        }
    }
}
