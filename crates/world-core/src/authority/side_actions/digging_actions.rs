//! Chocobo digging in play (`crate::side_systems::digging`), the dig
//! command's common part; A Moogle Kupo d'Etat's chest is asked first
//! (`amk_actions::dig`).
use super::*;
use crate::side_systems::digging as dg;

/// Why the rider cannot dig yet.
pub(in crate::authority) fn waits(state: &State) -> bool {
    let rank = state.side.dig.rank();
    state.clock.ticks() < state.side_run.digging.ready(rank)
}

/// Whether the area has anything to dig for.
pub(in crate::authority) fn here(state: &State) -> bool {
    zone_of(state).is_some_and(|z| dg::zone(z).is_some())
}

/// A dig under way (the Greens are paid): what it finds.
pub(in crate::authority) fn dig(state: &mut State) {
    const NOTHING: Event = Event::new("You dig and dig, but find nothing.", [0; 4]);
    let now = state.clock.ticks();
    let at = state.player.position;
    let near = state
        .side_run
        .digging
        .last
        .is_some_and(|(_, last)| last.distance(at) < dg::NEAR);
    let day = crate::side_systems::day(now);
    let tired = state.session_rules.fishing_limit() == crate::fishing::FatigueLimit::Retail
        && state.side.dig.dug(day) >= dg::DAILY;
    state.side_run.digging.last = Some((now, at));
    let Some(zone) = zone_of(state)
        .and_then(dg::zone)
        .filter(|_| !near && !tired)
    else {
        log(state, NOTHING);
        return;
    };
    let sky = dg::Sky {
        weather: crate::zone_weather::table()
            .id_at(zone.zone, now)
            .unwrap_or(0),
        weekday: (now / (crate::clock::TICKS_PER_MINUTE * 1440) % 8) as u8,
        moon: crate::fishing::Sky::from_clock(state.clock).moon,
    };
    let mut draw = draws(state, 0x4449_4721);
    match dg::dig(zone, state.side.dig.rank(), sky, &mut draw) {
        Some(item) => {
            if state.fish_give(item, 1) {
                log(
                    state,
                    Event::new("You dig up: {item0}.", [i32::from(item), 0, 0, 0]),
                );
            } else {
                log(
                    state,
                    Event::new(
                        "You dig up: {item0}, but have no room and throw it away.",
                        [i32::from(item), 0, 0, 0],
                    ),
                );
            }
            state.side.dig.found(day);
        }
        None => log(state, NOTHING),
    }
    if state.side.dig.gain(draw() % 100 < 15) {
        let tenths = i32::from(state.side.dig.tenths);
        log(
            state,
            Event::new(
                "Your digging skill rises to {0}.{1}.",
                [tenths / 10, tenths % 10, 0, 0],
            ),
        );
    }
}
