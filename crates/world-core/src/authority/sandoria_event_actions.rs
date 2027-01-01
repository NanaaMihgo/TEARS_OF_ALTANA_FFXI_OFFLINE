//! re777: the host side of the San d'Oria owned-event missions
//! (`crate::sandoria_events`). The San d'Oria record changes exactly as it
//! did before; each served transition also names the owned event
//! presentation plays (`State::sandoria_event`, once per serial). A gate
//! guard's offer waits for the event's outcome (`Command::MissionEventResult`)
//! and withdraws the acceptance when the event ends on the decline answer.
use super::*;
use crate::sandoria_events::{self as se, Cue};

/// Publish `cue` for presentation; a confirming cue is also awaited.
pub(super) fn play(state: &mut State, cue: Cue) {
    publish(&mut state.sandoria_event, &mut state.sandoria_pending, cue);
}

/// [`play`] on the two fields (for callers holding other borrows of the
/// state, such as the loaded area).
pub(super) fn publish(event: &mut Option<Cue>, pending: &mut Option<Cue>, cue: Cue) {
    let serial = event.map_or(1, |c| c.serial + 1);
    let cue = Cue { serial, ..cue };
    *event = Some(cue);
    *pending = cue.confirms.is_some().then_some(cue);
}

/// What gate guard `guard` just said (the cue after serial `before`), in the
/// guard's own event. A guard who spoke of a mission says nothing else
/// (`resident`: what the town's people said before).
pub(super) fn said_by(
    state: &mut State,
    guard: Option<u32>,
    before: Option<u64>,
    resident: Option<crate::lsb_talk::Cue>,
) {
    let Some(guard) = guard.filter(|g| crate::nation_mission::gate_guard(*g)) else {
        return;
    };
    let new = |c: &Cue| Some(c.serial) != before;
    if !state.sandoria_event.as_ref().is_some_and(new) {
        return;
    }
    for cue in [&mut state.sandoria_event, &mut state.sandoria_pending] {
        if let Some(c) = cue.filter(new) {
            *cue = Some(se::said_by(c, guard));
        }
    }
    state.resident_talk = resident;
}

/// The host accepted `mission` from the gate guard (`before`: the progress
/// before the acceptance).
pub(super) fn offered(
    state: &mut State,
    before: crate::nation_mission::Progress,
    mission: crate::nation_mission::Id,
) {
    if let Some(cue) = se::offer(before, mission) {
        play(state, cue);
    }
}

/// re781: the host accepted a 6-1..9-2 mission from the gate guard.
pub(super) fn offered_later(state: &mut State, offered: se::Offered) {
    if let Some(cue) = se::later::offer(offered) {
        play(state, cue);
    }
}

/// re781: [`publish`] a 6-1..9-2 step's cue (`sandoria_events::later`), if
/// it names one.
pub(super) fn publish_later(event: &mut Option<Cue>, pending: &mut Option<Cue>, cue: Option<Cue>) {
    if let Some(cue) = cue {
        publish(event, pending, cue);
    }
}

/// The gate guard was talked to with a mission active.
pub(super) fn reminded(state: &mut State) {
    if let Some(cue) = se::reminder(state.nation_mission) {
        play(state, cue);
    }
}

/// A served mission completed at the gate guard.
pub(super) fn completed(state: &mut State, mission: crate::nation_mission::Id) {
    if let Some(cue) = se::completion(mission) {
        play(state, cue);
    }
}

/// re779: a fish handed in at the gate guard that does not complete 3-2
/// (`before`: the record before the hand-in).
pub(super) fn handed_in(state: &mut State, before: crate::nation_mission::Progress) {
    if let Some(cue) = se::handed_in(before, state.nation_mission) {
        play(state, cue);
    }
}

/// re779: a step carried out with `actor` (`sandoria_events::step`).
pub(super) fn stepped(state: &mut State, before: crate::nation_mission::Progress, actor: u32) {
    let after = state.nation_mission;
    // re824: a Trust cipher this step hands over (`trust_actions`).
    let cipher = super::trust_actions::mission_cipher(
        &state.trust,
        &mut state.inventory,
        &state.storage,
        before,
        after,
        actor,
    );
    publish_step(
        &mut state.sandoria_event,
        &mut state.sandoria_pending,
        before,
        after,
        actor,
    );
    super::trust_actions::cipher_given(
        &mut state.battle,
        state.clock.ticks(),
        &mut state.sandoria_event,
        cipher,
    );
}

/// [`stepped`] on the two fields.
pub(super) fn publish_step(
    event: &mut Option<Cue>,
    pending: &mut Option<Cue>,
    before: crate::nation_mission::Progress,
    after: crate::nation_mission::Progress,
    actor: u32,
) {
    if let Some(cue) = se::step(before, after, actor) {
        publish(event, pending, cue);
    }
}

pub(super) fn sword_returned(state: &mut State) {
    play(state, se::sword_returned());
}

pub(super) fn investigated(state: &mut State, kind: se::Investigation) {
    play(state, se::investigation(kind));
}

/// The outcome of the awaited offer event, if one is awaited. An event that
/// could not play keeps the acceptance (the authored path); one that ended
/// on another answer than the accepting one withdraws it.
pub(super) fn result(state: &mut State, played: bool, work: i32) -> Option<bool> {
    let cue = state.sandoria_pending.take()?;
    let offered = cue.confirms?;
    if !played || se::confirmed(cue, work) {
        return Some(true);
    }
    // re781: a 6-1..9-2 acceptance withdraws from its own record.
    let declined = match offered {
        se::Offered::Nation(mission) => state
            .nation_mission
            .withdraw(mission)
            .then_some(crate::battle::Kind::NationMissionDeclined(mission)),
        se::Offered::Royal(mission) => state
            .royal_mission
            .withdraw(mission)
            .then_some(crate::battle::Kind::LaterMissionDeclined(mission.label())),
        se::Offered::RankSeven(mission) => state
            .rank_seven
            .withdraw(mission)
            .then_some(crate::battle::Kind::LaterMissionDeclined(mission.label())),
        se::Offered::Finale(mission) => state
            .finale
            .withdraw(mission)
            .then_some(crate::battle::Kind::LaterMissionDeclined(mission.label())),
    };
    let withdrawn = declined.is_some();
    if let Some(kind) = declined {
        state.battle.push(state.clock.ticks(), kind);
        if let Some(npc) = state
            .npcs
            .iter_mut()
            .find(|npc| npc.id == crate::nation_mission::ENDRACION)
        {
            npc.pages = state.nation_mission.pages(state.inventory);
        }
    }
    Some(withdrawn)
}
