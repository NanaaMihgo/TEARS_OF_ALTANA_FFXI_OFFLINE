//! The chocobo renters without an event of their own here (`crate::chocobo`):
//! Al Zahbi's, the [S] cities' and the field's rent by a menu.
use super::*;
use crate::authority::chocobo_actions as ride;
use crate::chocobo;

pub(super) fn is_renter(id: u32) -> bool {
    chocobo::renter(id).is_some_and(|r| r.succeed == 0)
}

pub(super) fn words(state: &State, id: u32) -> String {
    match ride::stable_of(state, id) {
        Some((_, s)) if !state.quest_log.has_key(chocobo::LICENCE) => {
            format!(
                "I rent chocobos to holders of a chocobo license, from level {}.",
                s.level
            )
        }
        Some((_, s)) if !ride::qualifies(state, s) => {
            format!("You need to be level {} to rent a chocobo here.", s.level)
        }
        _ => "Would you like to rent a chocobo?".into(),
    }
}

pub(super) fn page(state: &State, id: u32) -> Option<Page> {
    let (_, stable) = ride::stable_of(state, id)?;
    let mut out = Page::default();
    if ride::qualifies(state, stable) && state.ride.is_none() {
        let price = ride::price(state, stable);
        out.rows.push(
            Row::new(format!("Rent a chocobo | {price} gil"), Act::Rent)
                .unless((state.wallet.gil() < price).then(|| "Not enough gil".into())),
        );
    }
    Some(out)
}
