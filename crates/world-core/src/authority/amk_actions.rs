//! A Moogle Kupo d'Etat in play (`crate::amk`): the speakers and markers
//! play their owned events on the maw channel (`State::maw_event`) where the
//! engine plays the step in the zone the original plays it in; the Mog House
//! moogle answers through the room's own intent; helm points and Outer
//! Horutoto's Cardians give the missions' key items; the Cardian
//! confrontation calls its monsters as quest monsters
//! (`crate::quest_spawns`, caller `amk:5`); a rider digs with
//! [`Command::ChocoboDig`].
//!
//! The record (`State::amk`) is kept beside the save (`world_host::amk`);
//! its key items are the quest log's (`State::quest_log`). The confrontation
//! (`State::amk_fight`), the digging spot and the last dig are session
//! state: an area change starts them afresh.
use super::*;
use crate::amk::{self, Beat, Log};
use crate::event_answer::Otherwise;

/// The Map of the Quicksand Caves (quest log key item 425).
const QUICKSAND_MAP: u16 = 425;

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
        .push(state.clock.ticks(), crate::battle::Kind::Moogle(line));
}

/// The line's markers of `zone` where their spot stands on this collision
/// (undrawn talk targets at LandSandBoat's spots).
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    let spots: Vec<(u32, &str, Vec3)> = match zone {
        amk::OUTER_HORUTOTO_RUINS => vec![(amk::PLANAR_QM, "???", amk::PLANAR_QM_AT)],
        amk::SEA_SERPENT_GROTTO => vec![
            (amk::SHADY_SCONCE, "Shady Sconce", amk::SHADY_SCONCE_AT),
            (
                amk::WATERFALL_BASIN,
                "Waterfall Basin",
                amk::WATERFALL_BASIN_AT,
            ),
        ],
        amk::QUICKSAND_CAVES => std::iter::once((
            amk::GOBLIN_GEOLOGIST,
            "Goblin Geologist",
            amk::GOBLIN_GEOLOGIST_AT,
        ))
        .chain(amk::MARKERS.iter().map(|(id, at)| (*id, "???", *at)))
        .collect(),
        amk::CHAMBER_OF_ORACLES => vec![(
            amk::SHIMMERING_CIRCLES[1],
            "Shimmering Circle",
            amk::SHIMMERING_CIRCLE_AT,
        )],
        _ => amk::FESTIVAL
            .iter()
            .filter(|(z, ..)| *z == zone)
            .map(|(_, id, name, at)| (*id, *name, *at))
            .collect(),
    };
    spots
        .into_iter()
        .filter_map(|(id, name, at)| {
            let g = collision.ground(Vec2::new(at.x, at.z), at.y + 2.)?;
            ((g.height - at.y).abs() <= 2.).then(|| Npc {
                id,
                name: name.to_owned(),
                position: Vec3::new(at.x, g.height, at.z),
                pages: vec![amk::text::NOTHING.into()],
            })
        })
        .collect()
}

/// Whether resident `id` of `zone` speaks for the line (it then has a page).
pub(super) fn actor(zone: u16, id: u32) -> bool {
    (zone, id) == (amk::UPPER_JEUNO, amk::INCONSPICUOUS_DOOR)
        || (zone, id) == (amk::WINDURST_WALLS, amk::SHANTOTTO)
}

/// Speaking to (or examining) `actor`: `true` when a step answered.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone(state) else {
        return false;
    };
    let before = (state.amk, state.quest_log);
    let mut record = state.amk;
    let mut keys = state.quest_log;
    let r = roll(state, u64::from(actor));
    let fight_open = state.amk_fight.is_some_and(|f| !f.ended);
    let beat = match (zone, actor) {
        (amk::UPPER_JEUNO, amk::INCONSPICUOUS_DOOR) => record.door(&mut keys, r),
        (amk::WINDURST_WALLS, amk::SHANTOTTO) => record.shantotto(&mut keys, state.wallet.gil()),
        (amk::OUTER_HORUTOTO_RUINS, amk::PLANAR_QM) if !fight_open => record.planar_qm(&mut keys),
        (amk::SEA_SERPENT_GROTTO, amk::SHADY_SCONCE) => record.shady_sconce(),
        (amk::SEA_SERPENT_GROTTO, amk::WATERFALL_BASIN) => record.waterfall_basin(),
        (amk::QUICKSAND_CAVES, amk::GOBLIN_GEOLOGIST) => {
            let map = keys.has_key(QUICKSAND_MAP);
            record.geologist(&mut keys, map, r)
        }
        (amk::QUICKSAND_CAVES, a) => match amk::marker_index(a) {
            Some(i) => record.marker(&mut keys, i),
            None => None,
        },
        (amk::CHAMBER_OF_ORACLES, a) if amk::SHIMMERING_CIRCLES.contains(&a) => {
            record.shimmering_circle(&keys)
        }
        _ => record.festival(&mut keys, zone, actor, r),
    };
    let Some(beat) = beat else {
        return false;
    };
    if beat.gil > 0 && !state.wallet.debit(beat.gil) {
        return false;
    }
    state.amk = record;
    state.quest_log = keys;
    apply(state, actor, beat, before);
    true
}

/// Arriving: Castle Zvahl Baileys' festival scene (mission 12).
pub(super) fn arrive(state: &mut State) {
    let before = (state.amk, state.quest_log);
    let mut record = state.amk;
    let Some(beat) = zone(state).and_then(|z| record.arrive(z)) else {
        return;
    };
    state.amk = record;
    apply(state, 0, beat, before);
}

/// Carries out a step: the items it takes, the confrontation it opens, its
/// owned event and its lines (held for the answer where one settles it).
fn apply(
    state: &mut State,
    actor: u32,
    beat: Beat,
    before: (amk::Record, crate::quest_log::Ledger),
) {
    if beat.items {
        for item in amk::DRENCHED_ITEMS {
            state.inventory.remove(item, 1);
        }
    }
    if let Some(count) = beat.fight {
        state.amk_fight = Some(amk::Fight::new(count));
    }
    let page: Vec<String> = beat
        .log
        .iter()
        .filter_map(|l| match l {
            Log::Text(t) if !t.is_empty() => Some((*t).to_owned()),
            _ => None,
        })
        .collect();
    if !page.is_empty() {
        if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
            npc.pages = vec![page.join(" ")];
        }
    }
    if beat.event != 0 {
        let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
        state.maw_event = Some((beat.zone, beat.event, serial, beat.params));
        if let Some(keeps) = beat.keeps {
            super::event_answer_actions::expect(
                state,
                actor,
                keeps,
                Otherwise::Moogle {
                    record: Box::new(before.0),
                    ledger: Box::new(before.1),
                    gil: beat.gil,
                    lines: beat.log,
                },
            );
            return;
        }
    }
    for line in beat.log {
        log(state, line);
    }
}

/// The Mog House moogle spoken to (missions 1 and 2): `true` when it had
/// something for the line. Only in a Mog House of the character's nation.
pub(super) fn moogle(state: &mut State) -> bool {
    let Some(visit) = state.mog_house.visit else {
        return false;
    };
    let home = crate::mog_house::exit(visit.zone, visit.entrance)
        .and_then(|e| e.nation)
        .is_some_and(|n| Some(n) == state.career.campaign());
    let level = crate::melee_skills::career_level(state.career);
    let items = amk::DRENCHED_ITEMS
        .iter()
        .all(|i| state.inventory.count(*i) > 0);
    let before = (state.amk, state.quest_log);
    let mut record = state.amk;
    let Some(beat) = record.moogle(home, level, items) else {
        return false;
    };
    state.amk = record;
    apply(state, 0, beat, before);
    true
}

/// A helm point used (mission 4's key items).
pub(super) fn helm(state: &mut State, kind: crate::helm::Kind) {
    let Some(zone) = zone(state) else {
        return;
    };
    let r = roll(state, 0x4845_4c4d) % 100;
    let mut keys = state.quest_log;
    if let Some(line) = state
        .amk
        .helm(&mut keys, kind, crate::field_drops::region(zone), r)
    {
        state.quest_log = keys;
        log(state, line);
    }
}

/// A field monster `id` defeated: a Cardian of Outer Horutoto Ruins may
/// leave its suit's orb (mission 6).
pub(super) fn defeat(state: &mut State, id: u32) {
    if zone(state) != Some(amk::OUTER_HORUTOTO_RUINS) {
        return;
    }
    let Some(spawn) = super::field_kin(state, id) else {
        return;
    };
    let Some(orb) = amk::suit_orb(&spawn.name) else {
        return;
    };
    let r = roll(state, u64::from(id)) % 1000 + 1;
    let mut keys = state.quest_log;
    if let Some(line) = state.amk.cardian_drop(&mut keys, orb, spawn.level, r) {
        state.quest_log = keys;
        log(state, line);
    }
}

/// Whether the confrontation's Cardian `id` stands.
pub(super) fn cardian_up(state: &State, id: u32) -> bool {
    amk::cardian(id).is_some_and(|i| state.amk_fight.is_some_and(|f| f.up(i)))
}

/// The confrontation's Cardian `id` defeated: the last one wins it.
pub(super) fn cardian_defeated(state: &mut State, id: u32) -> bool {
    let (Some(i), Some(mut fight)) = (amk::cardian(id), state.amk_fight) else {
        return false;
    };
    let last = fight.defeat(i);
    if last {
        fight.ended = true;
    }
    state.amk_fight = Some(fight);
    if last {
        let mut record = state.amk;
        let mut keys = state.quest_log;
        if let Some(beat) = record.fight_won(&mut keys) {
            state.amk = record;
            state.quest_log = keys;
            for line in beat.log {
                log(state, line);
            }
        }
    }
    true
}

/// One host tick: the confrontation is lost when the character falls or
/// strays beyond LandSandBoat's limit from the ???.
pub(super) fn tick(state: &mut State) {
    let Some(mut fight) = state.amk_fight.filter(|f| !f.ended) else {
        return;
    };
    let at = state.player.position;
    let d = Vec2::new(at.x - amk::PLANAR_QM_AT.x, at.z - amk::PLANAR_QM_AT.z).length();
    if state.health.hp == 0 || d > amk::FIGHT_REACH {
        fight.ended = true;
        state.amk_fight = Some(fight);
        log(state, Log::Text(amk::text::FIGHT_LOST));
    }
}

/// [`Command::ChocoboDig`]: a rider with Gysahl Greens digs (mission 7's
/// chest). `true` when a dig happened (one Gysahl Green used).
pub(super) fn dig(state: &mut State) -> bool {
    let Some(zone) = zone(state) else {
        return false;
    };
    let waits = if super::side_actions::digging_actions::here(state) {
        super::side_actions::digging_actions::waits(state)
    } else {
        state
            .amk_dig_at
            .is_some_and(|t| state.clock.ticks() < t + amk::DIG_WAIT)
    };
    let refused = if state.ride.is_none() {
        Some(amk::text::DIG_NO_RIDE)
    } else if state.craft_held(amk::GYSAHL_GREENS) == 0 {
        Some(amk::text::DIG_NO_GREENS)
    } else if waits {
        Some(amk::text::DIG_WAIT)
    } else {
        None
    };
    if let Some(line) = refused {
        log(state, Log::Text(line));
        return false;
    }
    state.craft_take(amk::GYSAHL_GREENS, 1);
    state.amk_dig_at = Some(state.clock.ticks());
    let spot = match state.amk_dig_spot {
        Some(s) => s,
        None => {
            let s = (roll(state, 0x4449_4747) % 16) as usize;
            state.amk_dig_spot = Some(s);
            s
        }
    };
    let mut keys = state.quest_log;
    let lines = state.amk.dig(&mut keys, zone, state.player.position, spot);
    // Without the moogle's chest it is an ordinary dig
    // (`crate::side_systems::digging`).
    if matches!(lines[..], [Log::Text(amk::text::DIG_NOTHING)])
        && super::side_actions::digging_actions::here(state)
    {
        super::side_actions::digging_actions::dig(state);
        return true;
    }
    // The next dig waits after the moogle's chest too.
    state.side_run.digging.last = Some((state.clock.ticks(), state.player.position));
    state.quest_log = keys;
    for line in lines {
        log(state, line);
    }
    true
}

impl Authority {
    /// An ended confrontation closes once nothing fights: its Cardians
    /// leave (the area's quest monsters are dismissed).
    pub(super) fn settle_moogle_fight(&mut self) {
        let state = self.state.as_ref();
        if state.amk_fight.is_some_and(|f| !f.ended) {
            return;
        }
        let present = (0..amk::CARDIANS).any(|i| state.quest_spawn_present(amk::CARDIAN_FIRST + i));
        if !present && state.amk_fight.is_none() {
            return;
        }
        if state.practice.is_some_and(|r| r.active())
            || state.ambient.has_rounds()
            || state.conversation.is_open()
        {
            return;
        }
        if present && self.dismiss_quest_spawns().is_err() {
            return;
        }
        self.state.as_mut().amk_fight = None;
    }
}

#[cfg(test)]
#[path = "amk_tests.rs"]
mod tests;
