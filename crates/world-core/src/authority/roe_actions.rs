//! Records of Eminence in the authority (`crate::roe`): the day's
//! objective, what counts toward it, its reward, and the people who sell
//! for sparks (`warp_network::Role::Eminence`), whose open dialogue offers
//! the stock as `Command::Warp(Choice::Eminence(row))` rows.
use super::*;
use crate::roe;
use crate::warp_network as wn;

fn log(state: &mut State, event: roe::Event) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Eminence(event));
}

/// A new Vana'diel day brings another objective.
pub(super) fn tick(state: &mut State) {
    if state.career.campaign().is_none() {
        return;
    }
    let day = roe::day(state.clock.ticks());
    if state.roe.turn(day) {
        log(state, roe::Event::New { day });
    }
}

fn deed(state: &mut State, deed: roe::Deed) {
    if state.career.campaign().is_none() {
        return;
    }
    // Abyssea counts toward none of them.
    let zone = state.area.as_ref().map(|a| a.binding().area_ordinal);
    if zone.is_some_and(crate::abyssea::is_abyssea) {
        return;
    }
    let day = roe::day(state.clock.ticks());
    let Some((count, paid)) = state.roe.count_deed(day, deed) else {
        return;
    };
    let Some(sparks) = paid else {
        log(state, roe::Event::Progress { day, count });
        return;
    };
    let exp = super::regime_actions::award_exp(state, roe::objective(day).exp);
    let total = state.roe.sparks();
    log(
        state,
        roe::Event::Complete {
            day,
            sparks,
            total,
            exp,
        },
    );
}

/// A field fight won against actor `id`, for `exp` experience before the
/// Settings rate.
pub(super) fn defeat(state: &mut State, exp: u32, id: u32) {
    let exp = state.session_rules.experience(exp);
    let ecosystem = roe::ecosystem(id);
    deed(state, roe::Deed::Defeat { ecosystem, exp });
}

/// A seal or crest went into the bag.
pub(super) fn seal(state: &mut State) {
    deed(state, roe::Deed::Seal);
}

impl State {
    /// The day's objective, its progress and the sparks held.
    pub fn eminence_lines(&self) -> [String; 2] {
        self.roe.lines(self.clock.ticks())
    }
    /// The menu of a sparks seller whose dialogue is open.
    pub fn eminence_menu(&self, site: &wn::Site) -> Option<wn::Menu> {
        self.career.campaign()?;
        let entries = roe::offers()
            .iter()
            .enumerate()
            .filter_map(|(row, o)| {
                let choice = wn::Choice::Eminence(u8::try_from(row).ok()?);
                Some(wn::Entry {
                    choice,
                    label: format!("{} | {} sparks", o.item.label(), o.sparks),
                    fee: 0,
                    blocker: self.eminence_blocker(site, choice),
                })
            })
            .collect();
        Some(wn::Menu {
            site: site.id,
            title: format!("{} | Records of Eminence", site.name),
            lines: self.eminence_lines().into(),
            entries,
        })
    }
    /// Why a sparks row cannot be taken now.
    pub fn eminence_blocker(&self, site: &wn::Site, choice: wn::Choice) -> Option<String> {
        if let Some(reason) = self.lifecycle_blocker(true) {
            return Some(reason.into());
        }
        let wn::Choice::Eminence(row) = choice else {
            return Some("This person does not offer that".into());
        };
        if site.role != wn::Role::Eminence || self.career.campaign().is_none() {
            return Some("Only the Records of Eminence people sell for sparks".into());
        }
        let Some(offer) = roe::offers().get(usize::from(row)) else {
            return Some("This person does not offer that".into());
        };
        // Gear in the bag needs the equipment rules, as a shop's does.
        if crate::kept_gear::is_gear(offer.item) && !self.inventory.loadout.enabled() {
            return Some("Upgrade campaign equipment rules first".into());
        }
        (self.roe.sparks() < offer.sparks).then(|| format!("Requires {} sparks", offer.sparks))
    }
}

/// Buy a sparks row. `Ok(false)` when it cannot be taken now.
pub(super) fn choose(
    state: &mut State,
    site: &wn::Site,
    choice: wn::Choice,
) -> Result<bool, String> {
    if state.eminence_blocker(site, choice).is_some() {
        return Ok(false);
    }
    let wn::Choice::Eminence(row) = choice else {
        return Ok(false);
    };
    let Some(offer) = roe::offers().get(usize::from(row)) else {
        return Ok(false);
    };
    // The item must fit before the sparks are spent.
    if !state.inventory.add(offer.item, 1) {
        log(state, roe::Event::BagFull);
        return Ok(true);
    }
    if !state.roe.spend(offer.sparks) {
        // Unreachable after the blocker; take the item back.
        state.inventory.remove(offer.item, 1);
        return Ok(false);
    }
    log(
        state,
        roe::Event::Bought {
            item: offer.item,
            sparks: offer.sparks,
        },
    );
    Ok(true)
}
