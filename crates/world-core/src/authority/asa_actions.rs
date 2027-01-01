//! A Shantotto Ascension in play (`crate::asa`): the arrival scenes of
//! Windurst Walls and the Sarutabaruta fields, the speakers and markers
//! (Trodden Snow and the six protocrystals: undrawn talk targets at
//! LandSandBoat's spots) on the maw channel (`State::maw_event`), and the
//! Cloister primes as quest monsters (`crate::quest_spawns`, caller
//! `asa:3`).
//!
//! The record (`State::asa`) is kept beside the save (`world_host::asa`);
//! its key items are the quest log's (`State::quest_log`). The called prime
//! (`State::asa_called`) is session state: an area change or a restore
//! sends it away.
use super::*;
use crate::asa::{self, Beat, Log};

fn zone(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

/// A draw from the clock (the engine's stand-in for LandSandBoat's
/// `math.random`).
fn roll(state: &State, salt: u64) -> u64 {
    (state.clock.ticks() ^ salt.rotate_left(29)).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 17
}

fn log(state: &mut State, line: Log) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Ascension(line));
}

/// The line's markers of `zone` where their spot stands on this collision
/// (undrawn talk targets at LandSandBoat's spots).
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    let mut spots: Vec<(u32, &str, Vec3)> = Vec::new();
    if zone == asa::QUFIM_ISLAND {
        spots.push((asa::TRODDEN_SNOW, "Trodden Snow", asa::TRODDEN_SNOW_AT));
    }
    if let Some((_, c)) = asa::cloister(zone) {
        spots.push((c.protocrystal, c.protocrystal_name, c.at));
    }
    spots
        .into_iter()
        .filter_map(|(id, name, at)| {
            let g = collision.ground(Vec2::new(at.x, at.z), at.y + 2.)?;
            ((g.height - at.y).abs() <= 2.).then(|| Npc {
                id,
                name: name.to_owned(),
                position: Vec3::new(at.x, g.height, at.z),
                pages: vec![asa::text::NOTHING.into()],
            })
        })
        .collect()
}

/// Whether resident `id` of `zone` speaks for the line (it then has a page).
pub(super) fn actor(zone: u16, id: u32) -> bool {
    asa::actor(zone, id)
}

/// Speaking to (or examining) `actor`: `true` when a step answered.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone(state) else {
        return false;
    };
    if !asa::actor(zone, actor) {
        return false;
    }
    let holds_kit = state.asa.kit().is_some_and(|kit| state.craft_held(kit) > 0);
    let mut record = state.asa;
    let mut keys = state.quest_log;
    let beat = if (zone, actor) == (asa::NORG, asa::ANDRAUSE) {
        record.andrause(&mut keys, roll(state, u64::from(actor)))
    } else {
        record.talk(&mut keys, zone, actor, holds_kit)
    };
    let Some(beat) = beat else {
        return false;
    };
    if beat.calls.is_some() && beat.calls == state.asa_called {
        // The prime already stands.
        return false;
    }
    state.asa = record;
    state.quest_log = keys;
    apply(state, actor, beat);
    true
}

/// Carries out a step: the item it takes, the gil it gives, the prime it
/// calls, its owned event (and the one that follows) and its lines.
fn apply(state: &mut State, actor: u32, beat: Beat) {
    if let Some(item) = beat.takes {
        state.craft_take(item, 1);
    }
    if beat.gil > 0 {
        state.wallet = state.wallet.prepare();
        state.wallet.credit(beat.gil);
    }
    if beat.supplies {
        for (item, count) in [
            (crate::znm::TRAPPER, 1),
            (crate::znm::PLATE, crate::znm::PLATES),
        ] {
            if state.inventory.count(item) == 0 && state.fish_give(item as u16, count) {
                state.battle.push(
                    state.clock.ticks(),
                    crate::battle::Kind::RewardObtained { item, count },
                );
            }
        }
    }
    if let Some(prime) = beat.calls {
        state.asa_called = Some(prime);
    }
    if beat.event != 0 {
        let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
        state.maw_event = Some((beat.zone, beat.event, serial, beat.params));
        // LandSandBoat's `startEvent` in `onEventFinish`: the next scene
        // plays as this one ends, whatever its answer.
        if let Some(next) = beat.follow {
            super::event_answer_actions::expect(
                state,
                actor,
                crate::event_answer::Keeps::Is(0),
                crate::event_answer::Otherwise::FollowUp {
                    zone: beat.zone,
                    event: next,
                    params: None,
                },
            );
        }
    }
    for line in beat.log {
        log(state, line);
    }
}

/// A Cloister prime defeated: the protocrystal will take its seal.
pub(super) fn defeated(state: &mut State, id: u32) {
    let keys = state.quest_log;
    if let Some(line) = state.asa.defeated(&keys, id) {
        state.asa_called = None;
        log(state, line);
    }
}

/// A picture of monster `id` came out (`crate::znm`): Andrause may want it.
pub(super) fn pictured(state: &mut State, id: u32) {
    let Some(source) = crate::field_drops::source(id) else {
        return;
    };
    if let Some(line) = state.asa.pictured(source.zone, &source.template) {
        log(state, line);
        log(state, Log::Wanted(state.asa.wanted()));
    }
}

/// Whether the called Cloister prime `id` stands.
pub(super) fn prime_up(state: &State, id: u32) -> bool {
    state.asa_called == Some(id) && state.asa.wants(&state.quest_log, id)
}

impl Authority {
    /// The line's arrival scenes: walking into this area from `from`
    /// (`riding`: on a rented chocobo). `true` when one played.
    pub fn asa_arrival(&mut self, from: Option<u16>, riding: bool) -> bool {
        let state = self.state.as_mut();
        let Some(zone) = zone(state) else {
            return false;
        };
        let level = crate::melee_skills::career_level(state.career);
        let r = roll(state, u64::from(zone));
        let mut record = state.asa;
        let Some(beat) = record.arrive(zone, from, level, riding, r) else {
            return false;
        };
        state.asa = record;
        apply(state, 0, beat);
        true
    }
}

#[cfg(test)]
#[path = "asa_tests.rs"]
mod tests;
