//! Abyssea's notorious monsters in play (`crate::abyssea_nms`): the ??? of
//! six Abyssea areas (undrawn markers at LandSandBoat's spots), the
//! monsters they call (quest monsters, `crate::quest_spawns`, caller
//! `abyssea`) and the key items a notorious monster's defeat gives. The
//! calls are session state (`State::abyssea_nms`): an arrival or a restore
//! sends the called monsters away. A called monster's loot is its
//! LandSandBoat drop list, paid as any field monster's
//! (`field_drop_actions::defeat`); its atma and key items are given with
//! the field notorious monsters' (`abyssea_actions::defeat`, which calls
//! [`key_items`]).
use super::*;
use crate::abyssea_nms::{self as nms, Examined, Log};

fn zone(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

pub(super) fn log(state: &mut State, line: Log) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::AbysseaNm(line));
}

/// A uniform draw for `id` at this tick and win count.
fn draw(state: &State, id: u32) -> u64 {
    let mut x = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(29)
        ^ u64::from(id).rotate_left(41);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// The ??? of `zone` where their spot stands on this collision.
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    nms::pops()
        .iter()
        .filter(|p| p.zone == zone)
        .filter_map(|p| {
            let at = p.spot();
            let g = collision.ground(Vec2::new(at.x, at.z), at.y + 2.)?;
            ((g.height - at.y).abs() <= nms::FLOOR_REACH).then(|| Npc {
                id: p.id,
                name: "???".into(),
                position: Vec3::new(at.x, g.height, at.z),
                pages: vec![nms::hint(p)],
            })
        })
        .collect()
}

/// Examine `actor`: a ??? of Abyssea. `true` when it called its monster.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone(state) else {
        return false;
    };
    if !nms::actor(zone, actor) {
        return false;
    }
    let mut session = std::mem::take(&mut state.abyssea_nms);
    let examined = session.examine(
        zone,
        actor,
        |item| state.craft_held(item) > 0,
        |key| state.quest_log.has_key(key),
    );
    state.abyssea_nms = session;
    let Examined::Calls(pop) = examined else {
        return false;
    };
    // No trade window: the items (or key items) are handed over as the ???
    // is examined.
    match &pop.needs {
        nms::Needs::Items(items) => {
            for item in items {
                state.craft_take(*item, 1);
                log(state, Log::Handed(*item));
            }
        }
        nms::Needs::Keys(keys) => {
            for key in keys {
                state.quest_log.spend_key(*key);
                log(state, Log::Spent(*key));
            }
        }
    }
    log(state, Log::Called(pop.monster));
    true
}

/// Whether Abyssea's called monster `id` stands (called, not yet
/// defeated).
pub(super) fn up(state: &State, id: u32) -> bool {
    state.abyssea_nms.up(id)
}

/// Where a called monster stands: beside the ??? that called it (engine
/// frame).
pub(super) fn spot(state: &State, id: u32) -> Option<Vec3> {
    state.abyssea_nms.spot(id)
}

/// A defeated monster: a called one is no longer called.
pub(super) fn defeated(state: &mut State, id: u32) {
    state.abyssea_nms.defeated(id);
}

/// The key items a notorious monster of Abyssea named `name` gives on its
/// defeat, each one time in five (`crate::abyssea_nms::KEY_ODDS`); a key
/// item already held is not given again.
pub(super) fn key_items(state: &mut State, id: u32, name: &str) {
    let d = draw(state, id);
    for (n, key) in nms::key_drops(name).iter().enumerate() {
        if nms::key_drawn(d, n) && state.quest_log.give_key(*key) {
            log(state, Log::Obtained(*key));
        }
    }
}

/// Arriving in an area: the called monsters are gone.
pub(super) fn arrive(state: &mut State) {
    state.abyssea_nms.arrive();
}

impl Authority {
    /// Abyssea's calls settle once nothing fights: the fallen leave the
    /// population, and a called monster not yet standing joins it.
    pub(super) fn settle_abyssea_nms(&mut self) {
        let state = self.state.as_ref();
        let Some(zone) = zone(state) else {
            return;
        };
        if !nms::AREAS.contains(&zone)
            || super::bcnm_actions::fighting(state)
            || state.conversation.is_open()
        {
            return;
        }
        let fallen = crate::quest_spawns::zone_spawns(zone).any(|s| {
            s.caller == crate::quest_spawns::Caller::Abyssea
                && state.quest_spawn_present(s.id)
                && !state.abyssea_nms.up(s.id)
        });
        if fallen && self.dismiss_quest_spawns().is_err() {
            return;
        }
        let state = self.state.as_ref();
        let called: Vec<u32> = state.abyssea_nms.called().collect();
        // No owned floor bears a monster that does not join: its call is
        // lost.
        if called.iter().any(|m| !state.quest_spawn_present(*m))
            && self.summon_quest_spawns().is_err()
        {
            let state = self.state.as_mut();
            for m in called {
                if !state.quest_spawn_present(m) {
                    state.abyssea_nms.forget(m);
                }
            }
        }
    }
}
