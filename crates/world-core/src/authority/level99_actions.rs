//! The ways into and out of the level-99 areas in play
//! (`crate::level99_areas`): the Undulating Confluences, the Veridical
//! Confluxes, the Shattered Telepoints' way into Reisenjima and its Ethereal
//! Ingress back, as undrawn talk targets at their spots.
//!
//! Examining an open way leaves a warp request of `Network::Level99` (no
//! fee) that the host carries out once the dialogue closes. A way with an
//! owned event plays it on the maw channel, and only its answer keeps the
//! request (`Otherwise::GatePassage`, as a gate passage's door); a way
//! without one goes at once with its engine line. A closed way answers
//! nothing here (its marker keeps its own page).
use super::*;
use crate::level99_areas::{self as l99, Gate};
use crate::warp_network as wn;

fn zone(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

/// The ways' sites of `zone` where their spot stands on this collision.
/// Qufim Island's Confluence and the telepoints are Rhapsodies of
/// Vana'diel's markers already (the area keeps the first of an id).
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    l99::markers(zone)
        .filter_map(|(id, name, at)| {
            let g = collision.ground(Vec2::new(at.x, at.z), at.y + 2.)?;
            ((g.height - at.y).abs() <= 2.).then(|| Npc {
                id,
                name: name.to_owned(),
                position: Vec3::new(at.x, g.height, at.z),
                pages: vec![l99::text::CLOSED.into()],
            })
        })
        .collect()
}

/// Whether the way's gate lets this character through.
fn open(state: &State, gate: Gate) -> bool {
    state.career.campaign().is_some()
        && match gate {
            Gate::Open => true,
            Gate::SetFree => state.rov.mission() >= crate::rov::SET_FREE,
            Gate::LandAfterTime => state.rov.mission() > crate::rov::LAND_AFTER_TIME,
        }
}

/// A warp request of `Network::Level99` index `index` from site `actor`.
pub(super) fn request(state: &mut State, actor: u32, index: u8) {
    let Some(scene) = state.area.as_ref().map(|a| a.binding().scene) else {
        return;
    };
    state.warp_request = Some(wn::Request {
        key: wn::Key {
            network: wn::Network::Level99,
            index,
        },
        scene,
        site: actor,
        home: state.player.position,
        fee: 0,
    });
    state.moving = false;
}

/// Examining `actor`: `true` when it is an open way and answered.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone(state) else {
        return false;
    };
    let Some((index, way)) = l99::way(zone, actor) else {
        return false;
    };
    if !open(state, way.gate) {
        return false;
    }
    let page = if let Some(reason) = state.warp_lifecycle_blocker() {
        reason.to_string()
    } else {
        request(state, actor, index);
        if let Some((event, keeps)) = way.event {
            let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
            state.maw_event = Some((zone, event, serial, Some([0; 8])));
            super::event_answer_actions::expect(
                state,
                actor,
                crate::event_answer::Keeps::Is(keeps),
                crate::event_answer::Otherwise::GatePassage,
            );
            crate::gate_passages::text::LEADS.to_string()
        } else {
            way.page().to_string()
        }
    };
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![page];
    }
    true
}

#[cfg(test)]
#[path = "level99_tests.rs"]
mod tests;
