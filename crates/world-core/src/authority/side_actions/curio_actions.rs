//! The Curio Vendor Moogles' menu (`crate::side_systems::curio`): the kinds
//! of goods, then the goods of the one chosen; a row buys one.
use super::*;
use crate::side_systems::curio::{self, Kind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    Open(Option<Kind>),
    Buy(u16, u32),
}

/// ENGINE-AUTHORED: the original's greeting is an event of its own.
pub(super) const WORDS: &str = "Curios for sale, kupo! What are you looking for?";

pub(super) fn page(state: &State, zone: u16) -> Page {
    let act = super::Act::Curio;
    let mut out = Page::default();
    let held = |key| state.quest_log.has_key(key);
    let Some(kind) = state.side_run.curio else {
        for kind in Kind::ALL {
            if !curio::offers(zone, kind, held).is_empty() {
                out.rows
                    .push(Row::new(kind.label(), act(Act::Open(Some(kind)))));
            }
        }
        return out;
    };
    out.rows.push(Row::new("Other goods", act(Act::Open(None))));
    for o in curio::offers(zone, kind, held) {
        let rare = crate::crafting::item(o.item).is_some_and(|i| i.rare());
        let blocker = if state.wallet.gil() < o.price {
            Some("Not enough gil".into())
        } else if rare && state.fish_held(o.item) > 0 {
            Some("You already hold one".into())
        } else {
            None
        };
        let label = format!(
            "{}: {} gil",
            crate::side_systems::item_name(o.item),
            o.price
        );
        out.rows
            .push(Row::new(label, act(Act::Buy(o.item, o.price))).unless(blocker));
    }
    out
}

pub(super) fn take(state: &mut State, act: Act) -> bool {
    match act {
        Act::Open(kind) => {
            state.side_run.curio = kind;
            true
        }
        Act::Buy(item, price) => {
            if state.wallet.gil() < price || !give(state, item, 1) {
                return false;
            }
            state.wallet.debit(price)
        }
    }
}
