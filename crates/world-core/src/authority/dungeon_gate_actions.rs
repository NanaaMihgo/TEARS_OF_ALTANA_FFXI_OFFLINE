//! The Eldieme Necropolis' alternating gates and Garlaige Citadel's
//! Banishing Gates in play (`crate::dungeon_gates`), and how the two key
//! items that open them are got.
use super::*;
use crate::battle::Kind;
use crate::dungeon_gates::{self as dg, Line, Part};
use crate::event_answer::{Keeps, Otherwise, Pending};

/// What door `id` of the area in play is, when it is one of these gates or
/// plates.
pub(super) fn part(state: &State, id: u32) -> Option<Part> {
    let door = state.field_doors.door(id)?;
    dg::part(state.field_doors.zone()?, door.tag)
}

fn say(state: &mut State, line: Line) {
    let text = state.field_doors.line(line).unwrap_or(line.engine());
    let now = state.clock.ticks();
    state.battle.push(
        now,
        match line {
            Line::Wish => Kind::PassageBlocked(text),
            _ => Kind::LimitBreakEvent(text),
        },
    );
}

/// Talk to door `id`: `false` when it is none of these.
pub(super) fn talk(state: &mut State, id: u32) -> bool {
    let Some(part) = part(state, id) else {
        return false;
    };
    let now = state.clock.ticks();
    match part {
        Part::Plate => swap(state),
        // Open already, or about to be.
        _ if state.field_doors.opens(id) => {}
        Part::Gate { .. } => {
            if state.quest_log.has_key(dg::ASTROLABE) {
                state
                    .field_doors
                    .open_for(id, now, Some(dg::ASTROLABE_HOLD));
            } else {
                let line = state.field_doors.locked_line();
                state.battle.push(now, Kind::PassageBlocked(line));
            }
        }
        Part::Banishing(gate) => banishing(state, id, gate),
    }
    true
}

/// A switch plate: every gate that stands open shuts once its doorway is
/// clear, every other one opens, and the plates turn over with them.
fn swap(state: &mut State) {
    let now = state.clock.ticks();
    let parts: Vec<(u32, Part)> = state
        .field_doors
        .doors()
        .iter()
        .filter_map(|d| Some((d.id, part(state, d.id)?)))
        .collect();
    // The plates stand as the even groups do.
    let pressed = parts
        .iter()
        .any(|(id, p)| *p == Part::Plate && state.field_doors.is_open(*id));
    for (id, part) in parts {
        let doors = &mut state.field_doors;
        match part {
            Part::Plate if pressed => doors.shut(id, now),
            Part::Gate { even } if even == pressed => doors.release(id, now),
            _ => {
                doors.open_for(id, now, None);
            }
        }
    }
    // ENGINE: said in words, as most of the gates are out of sight.
    state.battle.push(
        now,
        Kind::LimitBreakEvent(
            "Stone grinds on stone: the open gates close and the closed ones open.",
        ),
    );
}

fn banishing(state: &mut State, id: u32, gate: u8) {
    let now = state.clock.ticks();
    let feet = state.player.position;
    let outside = state
        .field_doors
        .door(id)
        .is_some_and(|d| dg::outside(gate, d.centre, feet));
    if state.quest_log.has_key(dg::POUCH) {
        // The line is the outer side's only.
        if outside {
            say(state, Line::Power);
        }
        state
            .field_doors
            .open_later(id, now + dg::POUCH_DELAY, dg::POUCH_HOLD);
    } else if !outside {
        // ENGINE: the inner latch, so nobody is shut in.
        state.field_doors.open_for(id, now, Some(dg::POUCH_HOLD));
    } else if dg::helpers(feet, state.career, &state.party_battle) >= dg::HELPERS {
        say(state, Line::Opens(gate));
        state
            .field_doors
            .open_for(id, now, Some(dg::plate_hold(gate)));
        state.dungeon_gates.helped[usize::from(gate) - 1] = true;
    } else {
        say(state, Line::Wish);
        state
            .battle
            .push(now, Kind::PassageBlocked(dg::HELPERS_NEEDED));
    }
}

/// Doors that closed this tick: a Banishing Gate the companions held says
/// so.
pub(super) fn closed(state: &mut State, ids: &[u32]) {
    for id in ids {
        if let Some(Part::Banishing(gate)) = part(state, *id) {
            if std::mem::take(&mut state.dungeon_gates.helped[usize::from(gate) - 1]) {
                say(state, Line::Closes(gate));
            }
        }
    }
}

/// Talk to `actor`: the ??? with the pouch or the astrolabe's seller.
/// `false` for anyone else, and at the ??? once the pouch is held.
pub(super) fn examine(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    if zone == dg::GARLAIGE {
        return crate::quest_log::point(zone, actor).is_some_and(|p| p.name == dg::POUCH_POINT)
            && find_pouch(state, actor);
    }
    let seller = zone == dg::SELLER.0
        && crate::lsb_npcs::row(actor).is_some_and(|r| (r.zone, r.name) == dg::SELLER);
    if seller {
        offer_astrolabe(state, actor);
    }
    seller
}

/// The ??? plays its own event; the pouch is the character's from the talk
/// on, so an install or a build that cannot play the event gives it too, and
/// leaving it be puts it back.
fn find_pouch(state: &mut State, actor: u32) -> bool {
    if !state.quest_log.give_key(dg::POUCH) {
        return false;
    }
    quest_log_actions::play_with(state, dg::GARLAIGE, actor, dg::POUCH_EVENT, [0; 8]);
    wait(
        state,
        dg::GARLAIGE,
        actor,
        dg::POUCH_EVENT,
        Otherwise::Pouch,
    );
    page(state, actor, dg::GOT_POUCH);
    true
}

fn offer_astrolabe(state: &mut State, actor: u32) {
    let zone = dg::SELLER.0;
    if state.quest_log.has_key(dg::ASTROLABE) {
        quest_log_actions::play_with(state, zone, actor, dg::SOLD, [0; 8]);
        return;
    }
    let event = if state.dungeon_gates.refused {
        dg::OFFER_AGAIN
    } else {
        dg::OFFER
    };
    let price = [dg::PRICE as i32, 0, 0, 0, 0, 0, 0, 0];
    quest_log_actions::play_with(state, zone, actor, event, price);
    wait(state, zone, actor, event, Otherwise::Astrolabe);
}

/// The event just named on the resident channel waits for its answer.
fn wait(state: &mut State, zone: u16, actor: u32, event: u16, otherwise: Otherwise) {
    state.event_answer = Some(Pending {
        zone,
        event,
        serial: state.resident_talk.map_or(0, |c| c.serial),
        actor,
        keeps: Keeps::Is(dg::PICKED_UP),
        otherwise,
    });
}

fn page(state: &mut State, actor: u32, text: &str) {
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![text.into()];
    }
}

/// The ???'s event ended: the pouch picked up, or left where it lies.
pub(super) fn pouch_answer(state: &mut State, actor: u32, keep: bool) {
    if keep {
        state
            .battle
            .push(state.clock.ticks(), Kind::LimitBreakEvent(dg::GOT_POUCH));
    } else {
        state.quest_log.spend_key(dg::POUCH);
    }
    // The event was the whole dialogue.
    page(state, actor, "Nothing out of the ordinary.");
    state.conversation.close();
}

/// The seller's event ended with `option`.
pub(super) fn astrolabe_answer(state: &mut State, option: i32) {
    if !dg::bought(option) {
        state.dungeon_gates.refused = true;
        return;
    }
    let line = if state.quest_log.has_key(dg::ASTROLABE) {
        return;
    } else if !state.wallet.debit(dg::PRICE) {
        dg::NO_GIL
    } else {
        state.quest_log.buy_key(dg::ASTROLABE);
        dg::GOT_ASTROLABE
    };
    state
        .battle
        .push(state.clock.ticks(), Kind::LimitBreakEvent(line));
}
