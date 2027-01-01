//! Treasure Caskets in play (`crate::side_systems::caskets`).
use super::*;
use caskets::Tried;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) enum Act {
    /// Look at the lock for a hunch.
    Examine,
    Tools,
    /// Choose the tens digit, or go back (0).
    Tens(u8),
    Guess(u8),
    /// Take the item at this place.
    Take(u8),
}

const THIEFS_TOOLS: u16 = 1022;

/// The zone's caskets, unseen until a monster leaves one where it fell.
pub(super) fn markers(zone: u16) -> Vec<super::super::Npc> {
    let Some(z) = caskets::zone(zone) else {
        return Vec::new();
    };
    (z.first..z.first + caskets::PLACES)
        .map(|id| super::super::Npc {
            id,
            name: "Treasure Casket".into(),
            position: glam::Vec3::ZERO,
            // Without a page it never answers in place of somebody near it.
            pages: Vec::new(),
        })
        .collect()
}

pub(super) fn defeated(state: &mut State, id: u32) {
    let Some(zone) = zone_of(state) else {
        return;
    };
    if state.career.campaign().is_none() || caskets::zone(zone).is_none() {
        return;
    }
    let Some(spawn) = super::super::field_kin(state, id) else {
        return;
    };
    // One of an area plan has a level of its own.
    let level = match crate::enemies::builtin().map(|c| c.actor(id)) {
        Ok(Ok(own)) if spawn.id != id => own.level,
        _ => spawn.level,
    };
    let mut draw = draws(state, id);
    if draw() % 100 >= caskets::PERCENT + state.side_run.valor.caskets() {
        return;
    }
    let Some(at) = super::super::control_position(state, id) else {
        return;
    };
    let now = state.clock.ticks();
    let Some(casket) = state.side_run.caskets.defeat(zone, level, now, &mut draw) else {
        return;
    };
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == casket) {
        npc.position = at;
        npc.pages = vec![String::new()];
        log(state, caskets::CONCEALED);
    } else {
        state.side_run.caskets.remove(casket);
    }
}

pub(super) fn tick(state: &mut State) {
    let now = state.clock.ticks();
    state.side_run.caskets.tick(now);
    // One that has gone answers no more.
    if now.is_multiple_of(30) {
        if let Some(z) = zone_of(state).and_then(caskets::zone) {
            let gone = z.first..z.first + caskets::PLACES;
            for npc in state.npcs.iter_mut().filter(|n| gone.contains(&n.id)) {
                if state.side_run.caskets.get(npc.id).is_none() {
                    npc.pages.clear();
                }
            }
        }
    }
}

/// Examine casket `id`: open it when it has no lock.
pub(super) fn examine(state: &mut State, id: u32) -> bool {
    let Some(c) = state.side_run.caskets.get_mut(id) else {
        return false;
    };
    let words = if c.lock.is_some() {
        "A brown casket. Its lock wants a number from 10 to 99."
    } else {
        "The casket is open."
    };
    c.opened |= c.lock.is_none();
    set_page(state, id, words.into());
    true
}

pub(super) fn page(state: &State, id: u32) -> Option<Page> {
    let c = state.side_run.caskets.get(id)?;
    let act = |a| super::Act::Casket(a);
    let mut out = Page::default();
    let Some(lock) = c.lock else {
        for (i, item) in c.items.iter().enumerate() {
            let label = amount(*item, if c.brown { caskets::count(*item) } else { 1 });
            let held = !c.brown && state.temporary.has(*item);
            out.rows.push(
                Row::new(label, act(Act::Take(i as u8)))
                    .unless(held.then(|| "You already hold that temporary item".into())),
            );
        }
        return Some(out);
    };
    out.lines.push(format!("{} chances left", lock.chances));
    if let Some(tens) = state.side_run.caskets.tens {
        for n in tens * 10..tens * 10 + 10 {
            out.rows.push(Row::new(n.to_string(), act(Act::Guess(n))));
        }
        out.rows.push(Row::new("Another number", act(Act::Tens(0))));
        return Some(out);
    }
    out.rows
        .push(Row::new("Examine the lock", act(Act::Examine)));
    if state.career.main() == Some(crate::jobs::Job::Thief) && state.fish_held(THIEFS_TOOLS) > 0 {
        out.rows
            .push(Row::new("Use Thief's Tools", act(Act::Tools)));
    }
    for tens in 1..10u8 {
        out.rows.push(Row::new(
            format!("Enter a number: {tens}0 to {tens}9"),
            act(Act::Tens(tens)),
        ));
    }
    Some(out)
}

pub(super) fn take(state: &mut State, id: u32, act: Act) -> bool {
    let mut draw = draws(state, id);
    let draws = [draw(), draw(), draw()];
    if let Act::Tens(t) = act {
        state.side_run.caskets.tens = (t > 0).then_some(t);
        return true;
    }
    if act == Act::Tools && !state.fish_take(THIEFS_TOOLS, 1) {
        return false;
    }
    let Some(c) = state.side_run.caskets.get_mut(id) else {
        return false;
    };
    let tried = match (act, &mut c.lock) {
        (Act::Examine, Some(lock)) => lock.examine(draws),
        (Act::Tools, Some(lock)) => Tried::Hunch(lock.pick(draws)),
        (Act::Guess(n), Some(lock)) => lock.guess(n),
        (Act::Take(i), None) => return hand_over(state, id, usize::from(i)),
        _ => return false,
    };
    state.side_run.caskets.tens = None;
    match tried {
        Tried::Opened => {
            if let Some(c) = state.side_run.caskets.get_mut(id) {
                c.lock = None;
                c.opened = true;
            }
            set_page(state, id, "The lock opens.".into());
        }
        Tried::Hunch(hunch) => {
            log(state, hunch);
            set_page(state, id, hunch.line());
        }
        Tried::Lost(hunch, number) => {
            log(state, hunch);
            log(state, number);
            gone(state, id);
        }
    }
    true
}

/// The casket goes, and its dialogue with it.
fn gone(state: &mut State, id: u32) {
    state.side_run.caskets.remove(id);
    if state.conversation.npc_id() == Some(id) {
        state.conversation.close();
    }
}

fn hand_over(state: &mut State, id: u32, i: usize) -> bool {
    let Some((brown, item)) = state
        .side_run
        .caskets
        .get(id)
        .and_then(|c| Some((c.brown, *c.items.get(i)?)))
    else {
        return false;
    };
    let given = if brown {
        give(state, item, caskets::count(item))
    } else {
        super::super::temporary_actions::give(state, item)
    };
    if !given {
        return false;
    }
    let Some(c) = state.side_run.caskets.get_mut(id) else {
        return false;
    };
    c.items.remove(i);
    if c.items.is_empty() {
        gone(state, id);
    }
    true
}
