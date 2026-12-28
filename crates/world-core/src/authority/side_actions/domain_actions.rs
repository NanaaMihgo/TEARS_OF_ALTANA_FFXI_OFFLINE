//! Domain points in play (`crate::side_systems::domain`): Escha's monsters
//! pay them and Alphollon C Meriard takes them.
use super::*;
use crate::side_systems::domain as dm;

/// His rows after the cursed pieces', once there are points.
pub(super) fn offer(state: &State, mut out: Page) -> Page {
    let points = state.side.domain;
    if points == 0 {
        return out;
    }
    out.lines.push(format!("Domain points: {points}"));
    let short = (points < dm::COST).then(|| "Not enough points".to_owned());
    out.rows.extend(dm::wares().map(|i| {
        Row::new(
            format!("{} | {} points", amount(i, 1), dm::COST),
            super::Act::Domain(i),
        )
        .unless(short.clone())
    }));
    out
}

pub(super) fn take(state: &mut State, item: u16) -> bool {
    if state.side.domain < dm::COST || !dm::wares().any(|i| i == item) || !give(state, item, 1) {
        return false;
    }
    state.side.domain -= dm::COST;
    true
}

pub(super) fn defeated(state: &mut State) {
    if zone_of(state).is_some_and(dm::pays) && state.side.domain < dm::MOST {
        state.side.domain = (state.side.domain + dm::EACH).min(dm::MOST);
        log(
            state,
            Event::new(
                "You obtain {0} Domain points. (Total: {1})",
                [dm::EACH as i32, state.side.domain as i32, 0, 0],
            ),
        );
    }
}
