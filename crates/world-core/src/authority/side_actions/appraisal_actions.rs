//! The unappraised items in play (`crate::side_systems::appraisal`): what
//! an Assault or Nyzul Isle gives, and Drahbah's rows.
use super::*;
use crate::side_systems::appraisal as ap;

pub(super) const WORDS: &str =
    "Something you cannot put a name to? Show me, and I shall tell you what it is.";

pub(super) fn page(state: &State) -> Page {
    let mut out = Page::default();
    let short = state.wallet.gil() < ap::GIL;
    for item in ap::kinds() {
        let held = state.fish_held(*item);
        if held > 0 {
            out.rows.push(
                Row::new(
                    format!("Appraise {} | {} gil", amount(*item, 1), ap::GIL),
                    super::Act::Appraise(*item),
                )
                .unless(short.then(|| format!("Needs {} gil", ap::GIL))),
            );
        }
    }
    out
}

pub(super) fn take(state: &mut State, item: u16) -> bool {
    let draw = draws(state, u32::from(item))();
    let mut trial = state.clone();
    let origin = trial.side.origins.take(item);
    let Some(result) = ap::result(item, origin, draw) else {
        return false;
    };
    if !trial.wallet.debit(ap::GIL) || !trial.fish_take(item, 1) {
        return false;
    }
    if !trial.fish_give(result, 1) {
        give_refused(state, result);
        return false;
    }
    if state.wallet.debit(ap::GIL) && state.fish_take(item, 1) {
        state.side.origins = trial.side.origins;
        log(
            state,
            Event::new(
                "The {item0} turns out to be: {item1}.",
                [i32::from(item), i32::from(result), 0, 0],
            ),
        );
        give(state, result, 1);
    }
    true
}

/// The lockbox's item of a mission the table has no loot for.
pub(crate) fn lockbox(mission: u8, seed: u64) -> Option<u16> {
    ap::lockbox(mission, crate::treasure::mix(seed))
}

/// `item` was given by origin `origin`: an unappraised one is remembered.
pub(crate) fn found(state: &mut State, item: u16, origin: u8) {
    if ap::kinds().contains(&item) {
        state.side.origins.found(item, origin);
    }
}

/// Notorious monster `id` of Nyzul Isle fell: what its coffer holds
/// (ENGINE-AUTHORED: handed over as it falls).
pub(crate) fn nyzul(state: &mut State, id: u32) {
    if let Some((item, origin)) = ap::nyzul(id, draws(state, id)()) {
        if give(state, item, 1) {
            found(state, item, origin);
        }
    }
}
