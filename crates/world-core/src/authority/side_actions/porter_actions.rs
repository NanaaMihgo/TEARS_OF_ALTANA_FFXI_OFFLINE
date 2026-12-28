//! Porter Moogles in play (`crate::side_systems::porter`).
use super::*;
use crate::side_systems::armor_trades::carried_as;
use crate::side_systems::porter as pt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    /// Every piece carried that a slip held lists.
    Store,
    /// Look at a slip, or back (255).
    Open(u8),
    Buy(u8),
    Retrieve(u16),
}

/// ENGINE-AUTHORED: a Porter Moogle's page.
pub(super) const WORDS: &str =
    "Kupo! I keep your equipment on storage slips. One of each piece on a slip's list, kupo!";
const BACK: u8 = 255;

pub(super) fn is_porter(id: u32) -> bool {
    crate::lsb_npcs::row(id).is_some_and(|r| r.name == pt::NAME)
}

/// The pieces the character carries that go on a slip held, by the slip's
/// numbers (`carried_as`: the engine's artifact pieces have others).
fn storable(state: &State) -> Vec<u16> {
    let mut out: Vec<u16> = (0..pt::slips().len() as u8)
        .filter(|s| state.side.slips.has(*s))
        .flat_map(|s| &pt::slips()[usize::from(s)])
        .copied()
        .filter(|i| {
            let held = carried_as(*i);
            crate::helm::known_item(held) && state.side.slips.takes(*i) && state.fish_held(held) > 0
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

pub(super) fn page(state: &State) -> Page {
    let act = |a| super::Act::Porter(a);
    let slips = &state.side.slips;
    let mut out = Page::default();
    if let Some(slip) = state.side_run.slip {
        out.rows.push(Row::new("Back", act(Act::Open(BACK))));
        for i in slips.on(slip) {
            out.rows
                .push(Row::new(amount(carried_as(i), 1), act(Act::Retrieve(i))));
        }
        return out;
    }
    let n = storable(state).len();
    out.rows.push(
        Row::new(format!("Store the {n} pieces you carry"), act(Act::Store))
            .unless((n == 0).then(|| "You carry nothing your slips take".into())),
    );
    for s in (0..pt::slips().len() as u8).filter(|s| slips.has(*s)) {
        let n = slips.on(s).count();
        out.rows.push(
            Row::new(
                format!("Storage Slip {:02}: {n} pieces", s + 1),
                act(Act::Open(s)),
            )
            .unless((n == 0).then(|| "Nothing is on it".into())),
        );
    }
    let short = state.wallet.gil() < pt::PRICE;
    for s in (0..pt::slips().len() as u8).filter(|s| !slips.has(*s)) {
        // What it would take of what is carried now.
        let list = &pt::slips()[usize::from(s)];
        let now = list
            .iter()
            .map(|i| carried_as(*i))
            .filter(|i| crate::helm::known_item(*i) && state.fish_held(*i) > 0)
            .count();
        let first = list
            .iter()
            .map(|i| carried_as(*i))
            .find(|i| crate::helm::known_item(*i))
            .map_or_else(String::new, |i| format!(", as {}", amount(i, 1)));
        out.rows.push(
            Row::new(
                format!(
                    "Buy Storage Slip {:02} | {} gil (takes {now} you carry{first})",
                    s + 1,
                    pt::PRICE
                ),
                act(Act::Buy(s)),
            )
            .unless(short.then(|| "Not enough gil".into())),
        );
    }
    out
}

pub(super) fn take(state: &mut State, act: Act) -> bool {
    match act {
        Act::Open(s) => state.side_run.slip = (s != BACK).then_some(s),
        Act::Buy(s) => {
            if !state.wallet.debit(pt::PRICE) {
                return false;
            }
            state.side.slips.held |= 1 << s;
            log(
                state,
                Event::new(
                    "You buy Moogle Storage Slip {0}.",
                    [i32::from(s) + 1, 0, 0, 0],
                ),
            );
        }
        Act::Store => {
            let mut n = 0;
            for item in storable(state) {
                if state.fish_take(carried_as(item), 1) {
                    state.side.slips.store(item);
                    n += 1;
                }
            }
            if n == 0 {
                return false;
            }
            log(
                state,
                Event::new("The moogle stores {0} pieces on your slips.", [n, 0, 0, 0]),
            );
        }
        Act::Retrieve(item) => {
            if !give(state, carried_as(item), 1) {
                return false;
            }
            state.side.slips.retrieve(item);
            if state
                .side_run
                .slip
                .is_some_and(|s| state.side.slips.on(s).next().is_none())
            {
                state.side_run.slip = None;
            }
        }
    }
    true
}
