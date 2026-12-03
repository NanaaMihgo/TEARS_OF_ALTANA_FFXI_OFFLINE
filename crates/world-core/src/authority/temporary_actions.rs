//! Temporary items in the authority (`crate::temporary_items`): the bag is
//! `State::temporary` (session only); [`Command::UseTemporaryItem`] uses
//! one (0 lists the bag in the log); [`give`] hands one over and [`clear`]
//! empties the bag as its content ends.
use super::*;
use crate::temporary_items::{self as tmp, Event, Use};

fn log(state: &mut State, event: Event) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Temporary(event));
}

/// Hand temporary item `id` over: logged as obtained, or as already held.
pub(super) fn give(state: &mut State, id: u16) -> bool {
    if state.temporary.give(id) {
        log(state, Event::Obtained(id));
        true
    } else {
        log(state, Event::AlreadyHeld);
        false
    }
}

/// Spend temporary item `id` (a tool used up, an item handed over).
pub(super) fn spend(state: &mut State, id: u16) -> bool {
    let spent = state.temporary.take(id);
    if spent {
        log(state, Event::Spent(id));
    }
    spent
}

/// The content the bag belongs to ended: it empties.
pub(super) fn clear(state: &mut State) {
    if !state.temporary.is_empty() {
        state.temporary.clear();
        log(state, Event::Gone);
    }
}

impl State {
    /// Why temporary item `id` cannot be used now.
    pub fn temporary_use_blocker(&self, id: u16) -> Option<&'static str> {
        if !self.temporary.has(id) {
            return Some("You do not have that temporary item");
        }
        let item = tmp::item(id)?;
        match item.use_ {
            Use::Tool => return Some("It is used at a gathering point"),
            Use::None => return Some("Its effect is not carried yet"),
            _ => {}
        }
        if self.health.hp == 0 {
            return Some("Downed");
        }
        if let Some(reason) = self.lifecycle_with_combat(false, true) {
            return Some(reason);
        }
        if self.player_action_blocked() {
            return Some("You cannot act");
        }
        if self.item_use.busy() || self.medicine.busy(0) {
            return Some("Using an item");
        }
        let caps = self.resource_caps();
        let (hp_full, mp_full) = (self.health.hp >= caps.hp, self.magic.mana >= caps.mp);
        match item.use_ {
            Use::Hp(_) if hp_full => Some("HP is full"),
            Use::Mp(_) if mp_full => Some("MP is full"),
            Use::Share(..) if hp_full && mp_full => Some("HP and MP are full"),
            _ => None,
        }
    }
}

/// [`Command::UseTemporaryItem`]: 0 lists the bag; another id is used when
/// [`State::temporary_use_blocker`] allows it.
pub(super) fn use_item(state: &mut State, id: u16) -> bool {
    if id == 0 {
        let held = state.temporary.held().to_vec();
        log(state, Event::Held(held.len().min(255) as u8));
        for h in held {
            log(state, Event::Listed(h));
        }
        return true;
    }
    if state.temporary_use_blocker(id).is_some() {
        return false;
    }
    let Some(item) = tmp::item(id) else {
        return false;
    };
    state.temporary.take(id);
    state.thf.break_hide();
    let caps = state.resource_caps();
    let (hp, mp) = match item.use_ {
        Use::Hp(n) => (n, 0),
        Use::Mp(n) => (0, n),
        Use::Share(h, m) => (
            (u32::from(caps.hp) * u32::from(h) / 100) as u16,
            (u32::from(caps.mp) * u32::from(m) / 100) as u16,
        ),
        Use::Tool | Use::None => (0, 0),
    };
    let before = (state.health.hp, state.magic.mana);
    if hp > 0 {
        state.health.heal_for_cap(hp, caps.hp);
    }
    state.magic.mana = state.magic.mana.saturating_add(mp).min(caps.mp);
    if state.health.hp == caps.hp && state.magic.mana == caps.mp {
        state.health.resting = None;
    }
    if let Some(round) = &mut state.practice {
        round.player_hp = state.health.hp;
    }
    log(
        state,
        Event::Used {
            item: id,
            hp: state.health.hp.saturating_sub(before.0),
            mp: state.magic.mana.saturating_sub(before.1),
        },
    );
    true
}
