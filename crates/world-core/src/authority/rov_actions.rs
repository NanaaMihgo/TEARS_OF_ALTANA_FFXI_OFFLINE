//! Rhapsodies of Vana'diel in play (`crate::rov`): the arrival scenes, the
//! trigger areas of Ru'Lude Gardens and Aht Urhgan Whitegate, the speakers
//! and markers (Norg's Oaken Door, the Shattered Telepoints, Qufim Island's
//! Undulating Confluence, the ??? of the Sea Serpent Grotto, the Yuhtunga
//! Jungle and the Cavernous Maws: undrawn talk targets at LandSandBoat's
//! spots), and Ophiotaurus and Siren as quest monsters
//! (`crate::quest_spawns`, caller `rov`).
//!
//! Scenes play on the maw channel (`State::maw_event`); Whitegate's second
//! event table's scenes on the mission channel
//! (`sandoria_event_actions::play`), which names the table.
//!
//! The record (`State::rov`) is kept beside the save (`world_host::rov`);
//! its key items are the quest log's (`State::quest_log`). The called
//! monster (`State::rov_called`) is session state: an area change or a
//! restore sends it away.
use super::*;
use crate::rov::{self, Beat, Log};

fn zone(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

fn log(state: &mut State, line: Log) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Rhapsodies(line));
}

/// What the line reads of the character's other lines.
pub(super) fn context(state: &State) -> rov::Context {
    rov::Context {
        level: crate::melee_skills::career_level(state.career),
        rank: super::field_drop_actions::nation_rank(state).1,
        support: state.career.support().unlocked(),
        zilart: state.zilart.completed(),
        cop: state.cop.completed(),
        toau: state.aht.completed(),
        wotg: state.wotg.mission(&state.key_items),
    }
}

/// The line's markers of `zone` where their spot stands on this collision
/// (undrawn talk targets at LandSandBoat's spots). Upper Jeuno's Door:"Marble
/// Bridge" is the Chains of Promathia session actor at its authored spot.
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    let mut spots = rov::markers(zone);
    if zone == rov::UPPER_JEUNO {
        let door = crate::cop_missions::MARBLE_BRIDGE_DOOR;
        spots.push((door.id, door.name, door.home));
    }
    spots
        .into_iter()
        .filter_map(|(id, name, at)| {
            // The Oaken Door's spot is its leaf's middle: the floor below it,
            // not the top of the leaf above.
            let up = if id == rov::OAKEN_DOOR { 0. } else { 2. };
            let g = collision.ground(Vec2::new(at.x, at.z), at.y + up)?;
            ((g.height - at.y).abs() <= 2.).then(|| Npc {
                id,
                name: name.to_owned(),
                position: Vec3::new(at.x, g.height, at.z),
                pages: vec![rov::text::NOTHING.into()],
            })
        })
        .collect()
}

/// Whether resident `id` of `zone` speaks for the line (it then has a page).
pub(super) fn actor(zone: u16, id: u32) -> bool {
    rov::actor(zone, id)
}

/// Speaking to (or examining) `actor`: `true` when a step answered.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone(state) else {
        return false;
    };
    if !rov::actor(zone, actor) {
        return false;
    }
    let cx = context(state);
    let held = state
        .rov
        .asks()
        .is_some_and(|(item, count)| state.craft_held(item) >= count);
    let before = (state.rov, state.quest_log);
    let mut record = state.rov;
    let mut keys = state.quest_log;
    let Some(beat) = record.talk(&mut keys, zone, actor, cx, held) else {
        return false;
    };
    if beat.calls.is_some() && beat.calls == state.rov_called {
        // The monster already stands.
        return false;
    }
    state.rov = record;
    state.quest_log = keys;
    apply(state, actor, beat, before);
    true
}

/// Carries out a step: the items it takes, the monster it calls, the page,
/// its owned event and its lines (held for the answer where one settles
/// it).
fn apply(
    state: &mut State,
    actor: u32,
    beat: Beat,
    before: (rov::Record, crate::quest_log::Ledger),
) {
    if let Some((item, count)) = beat.takes {
        state.craft_take(item, count);
    }
    if let Some(monster) = beat.calls {
        state.rov_called = Some(monster);
    }
    if let Some(page) = beat.page {
        if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
            npc.pages = vec![page.to_owned()];
        }
    }
    // A scene whose end carries the character on (`crate::level99_areas`):
    // the way is requested now and goes once the scene ends; an answer
    // other than the kept one withdraws it (a gate passage's door).
    if let (Some(index), true) = (beat.to, beat.event != 0) {
        super::level99_actions::request(state, actor, index);
        let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
        state.maw_event = Some((beat.zone, beat.event, serial, beat.params));
        super::event_answer_actions::expect(
            state,
            actor,
            beat.keeps.map_or(
                crate::event_answer::Keeps::IsNot(i32::MIN),
                crate::event_answer::Keeps::Is,
            ),
            crate::event_answer::Otherwise::GatePassage,
        );
        for line in beat.log {
            log(state, line);
        }
        return;
    }
    if beat.event != 0 {
        if let Some(table) = beat.table {
            super::sandoria_event_actions::play(
                state,
                crate::sandoria_events::table_cue(
                    beat.zone,
                    table,
                    beat.event,
                    beat.params.unwrap_or([0; 8]),
                ),
            );
        } else {
            let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
            state.maw_event = Some((beat.zone, beat.event, serial, beat.params));
            let keeps = beat
                .keeps
                .map(crate::event_answer::Keeps::Is)
                .or(beat.refuses.map(crate::event_answer::Keeps::IsNot));
            if let Some(keeps) = keeps {
                super::event_answer_actions::expect(
                    state,
                    actor,
                    keeps,
                    crate::event_answer::Otherwise::Rhapsodies {
                        record: Box::new(before.0),
                        ledger: Box::new(before.1),
                        lines: beat.log,
                        to_norg: beat.to_norg,
                    },
                );
                return;
            }
        }
    } else if beat.to_norg {
        to_norg(state);
    }
    for line in beat.log {
        log(state, line);
    }
    super::trust_actions::rov_ciphers(state);
}

/// The Beginning's kept answer: a warp to Norg's first Home Point (no fee).
pub(super) fn to_norg(state: &mut State) {
    let Some(scene) = state.area.as_ref().map(|a| a.binding().scene) else {
        return;
    };
    state.warp_request = Some(crate::warp_network::Request {
        key: crate::warp_network::Key {
            network: crate::warp_network::Network::HomePoint,
            index: rov::NORG_HOME_POINT,
        },
        scene,
        site: 0,
        home: state.player.position,
        fee: 0,
    });
    state.moving = false;
}

/// Ophiotaurus or Siren defeated: the mission's step.
pub(super) fn defeated(state: &mut State, id: u32) {
    let mut record = state.rov;
    let mut keys = state.quest_log;
    let lines = record.defeated(&mut keys, id);
    if lines.is_empty() {
        return;
    }
    state.rov = record;
    state.quest_log = keys;
    state.rov_called = None;
    for line in lines {
        log(state, line);
    }
    super::trust_actions::rov_ciphers(state);
}

/// Whether the called monster `id` stands.
pub(super) fn up(state: &State, id: u32) -> bool {
    state.rov_called == Some(id) && state.rov.wants(id)
}

/// Each authority tick: Ru'Lude Gardens' and Whitegate's trigger areas.
pub(super) fn area_tick(state: &mut State) {
    let Some(zone) = zone(state) else {
        return;
    };
    if !matches!(zone, rov::RULUDE_GARDENS | rov::AHT_URHGAN_WHITEGATE)
        || !matches!(state.rov.mission(), rov::CRASHING_WAVES | rov::TAKE_WING)
        || state.conversation.is_open()
    {
        return;
    }
    let p = state.player.position;
    let cx = context(state);
    let before = (state.rov, state.quest_log);
    let mut record = state.rov;
    let mut keys = state.quest_log;
    let Some(beat) = record.area(&mut keys, zone, p.x, p.z, cx) else {
        return;
    };
    state.rov = record;
    state.quest_log = keys;
    apply(state, 0, beat, before);
}

impl Authority {
    /// The line's arrival scenes: walking (or warping) into this area from
    /// `from`. `true` when one played.
    pub fn rov_arrival(&mut self, from: Option<u16>) -> bool {
        let state = self.state.as_mut();
        let Some(zone) = zone(state) else {
            return false;
        };
        let cx = context(state);
        let before = (state.rov, state.quest_log);
        let mut record = state.rov;
        let mut keys = state.quest_log;
        let Some(beat) = record.arrive(&mut keys, zone, from, cx) else {
            return false;
        };
        state.rov = record;
        state.quest_log = keys;
        apply(state, 0, beat, before);
        true
    }
}

#[cfg(test)]
#[path = "rov_tests.rs"]
mod tests;
