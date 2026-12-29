//! The two quests that unlock support jobs, Elder Memories (Isacio,
//! Selbina) and The Old Lady (Vera, Mhaura), and Gilgamesh's Introductory
//! Letter, which does in place of the items of either.
//!
//! Behaviour (LandSandBoat's `Isacio.lua` and `Vera.lua` read as a
//! reference; no code copied): both ask for a main job of level 18; the one
//! begun closes the other; with the letter (Rhapsodies of Vana'diel's Set
//! Free) held, speaking again to the person whose quest is under way
//! completes it. BG-Wiki (Gilgamesh's introductory letter, read 2026-12-26)
//! says the same: level 18, either person, speak twice.
//!
//! Elder Memories' place is the career's (`crate::support_job::Progress`),
//! The Old Lady's the quest log's; the log's Elder Memories follows the
//! career ([`follow`]).
//!
//! ENGINE-AUTHORED:
//! - Speaking to either with the item asked for held hands it over, as
//!   with the other quests of the log, and says so; Isacio asks in the
//!   engine's order (`support_job::ITEMS`). G and Trade do the same.
//! - The builds up to rc19 let the quest log complete either quest without
//!   unlocking anything: a completed one unlocks support jobs now.
//! - Those builds also let both be under way at once. Each goes on; the
//!   first to end closes the other.
use super::State;
use crate::battle::Kind;
use crate::quest_log::{chain, Chain, Status};
use crate::support_job::{self as sj, ISACIO, VERA};

const LETTER: u16 = crate::rov::GILGAMESHS_INTRODUCTORY_LETTER;

fn quest((log, id): (u8, u16)) -> &'static Chain {
    chain(log, id).expect("support job quest")
}

/// Whether the quest log's own steps leave `chain` to this module.
pub(super) fn owns(chain: &Chain) -> bool {
    [sj::ELDER_MEMORIES, sj::THE_OLD_LADY].contains(&(chain.log, chain.id))
}

fn carried(state: &State) -> bool {
    crate::campaign::nation_play(state.career.campaign())
}

fn say(state: &mut State, line: &'static str) {
    state
        .battle
        .push(state.clock.ticks(), Kind::LimitBreakEvent(line));
}

fn play(state: &mut State, quest: &Chain, actor: u32, event: u16, item: Option<u16>) {
    let zone = quest.steps[0].zone;
    let params = [item.map_or(0, i32::from), 0, 0, 0, 0, 0, 0, 0];
    super::quest_log_actions::play_with(state, zone, actor, event, params);
}

/// Support jobs open, unless they are; the other quest closes.
fn unlock(state: &mut State, other: (u8, u16)) {
    if state.career.unlock_support().unwrap_or(false) {
        say(
            state,
            "Support jobs unlocked. Choose one where you change jobs.",
        );
    }
    state.quest_log.withdraw(quest(other));
}

/// Completes `(log, id)` in the quest log.
fn complete(state: &mut State, key: (u8, u16)) {
    let c = quest(key);
    if state.quest_log.status(c.log, c.id) == Status::Accepted {
        while !state.quest_log.advance(c) {}
    } else {
        state.quest_log.mark(c.log, c.id, Status::Completed);
    }
}

/// The quest log follows the career, and a quest it holds completed has
/// unlocked support jobs.
fn follow(state: &mut State) {
    let status = |s: &State, (log, id): (u8, u16)| s.quest_log.status(log, id);
    for (key, other) in [
        (sj::ELDER_MEMORIES, sj::THE_OLD_LADY),
        (sj::THE_OLD_LADY, sj::ELDER_MEMORIES),
    ] {
        if status(state, key) == Status::Completed && !state.career.support().unlocked() {
            unlock(state, other);
        }
    }
    let support = state.career.support();
    let elder = quest(sj::ELDER_MEMORIES);
    if support.unlocked() {
        if status(state, sj::THE_OLD_LADY) != Status::Completed
            && status(state, sj::ELDER_MEMORIES) != Status::Completed
        {
            complete(state, sj::ELDER_MEMORIES);
        }
        return;
    }
    // (A full quest log has no place for it: then it waits.)
    while state.quest_log.steps_done(elder) < support.elder_steps()
        && state.quest_log.next_step(elder, u8::MAX).is_some()
    {
        state.quest_log.advance(elder);
    }
}

/// Once a second.
pub(super) fn tick(state: &mut State) {
    if state.clock.ticks().is_multiple_of(60) && carried(state) {
        follow(state);
    }
}

/// Isacio has just taken an item (the career moved on).
pub(super) fn handed(state: &mut State) {
    let support = state.career.support();
    let taken = sj::ITEMS[support.elder_steps().clamp(2, 4) - 2];
    super::quest_log_actions::handed_over(state, taken as u16, 1);
    follow(state);
    let elder = quest(sj::ELDER_MEMORIES);
    if support.unlocked() {
        state.battle.push(
            state.clock.ticks(),
            Kind::QuestCompleted {
                id: sj::QUEST_ID,
                gil: 0,
            },
        );
        state.quest_log.withdraw(quest(sj::THE_OLD_LADY));
    }
    // The step whose item he took: its event names the next item.
    let done = support.elder_steps().saturating_sub(1);
    if let Some(event) = elder.steps.get(done).and_then(|s| s.event) {
        let next = support.requested().map(|i| i as u16);
        play(state, elder, ISACIO, event, next);
    }
}

/// Speaking to Isacio or Vera: `true` when the quest answered.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let zone = state.area.as_ref().map(|a| a.binding().area_ordinal);
    let key = match (zone, actor) {
        (Some(crate::rov::SELBINA), ISACIO) => sj::ELDER_MEMORIES,
        (Some(crate::rov::MHAURA), VERA) => sj::THE_OLD_LADY,
        _ => return false,
    };
    if !carried(state) || state.lifecycle_blocker(true).is_some() {
        return false;
    }
    follow(state);
    let own = quest(key);
    let isacio = actor == ISACIO;
    let (asks, other) = if isacio {
        (114, sj::THE_OLD_LADY)
    } else {
        (132, sj::ELDER_MEMORIES)
    };
    let letter = state.quest_log.has_key(LETTER) && !state.career.support().unlocked();
    match state.quest_log.status(own.log, own.id) {
        // The resident's own lines answer.
        Status::Completed => false,
        Status::Available => {
            if state.quest_log.status(other.0, other.1) != Status::Available
                || state.career.support().used()
            {
                return false;
            }
            if crate::melee_skills::career_level(state.career) < sj::LEVEL {
                if letter {
                    say(state, crate::rov::text::LETTER);
                }
                return false;
            }
            if state.quest_log.next_step(own, sj::LEVEL).is_none() {
                say(state, "Your quest log is full: finish another quest first.");
                return false;
            }
            let code = if isacio {
                if !state.career.accept_elder_memories().unwrap_or(false) {
                    return false;
                }
                follow(state);
                sj::QUEST_ID
            } else {
                state.quest_log.advance(own);
                own.code()
            };
            state
                .battle
                .push(state.clock.ticks(), Kind::QuestAccepted(code));
            let first = if isacio {
                sj::ITEMS[0] as u16
            } else {
                own.steps[1].trade[0].0
            };
            play(state, own, actor, own.steps[0].event.unwrap(), Some(first));
            if letter {
                say(
                    state,
                    "Speak again to show Gilgamesh's Introductory Letter.",
                );
            }
            true
        }
        Status::Accepted if letter => {
            complete(state, key);
            state.battle.push(
                state.clock.ticks(),
                Kind::QuestCompleted {
                    id: own.code(),
                    gil: 0,
                },
            );
            unlock(state, other);
            let last = own.steps.last().and_then(|s| s.event);
            play(state, own, actor, last.unwrap(), None);
            true
        }
        Status::Accepted if isacio => {
            let Some(item) = state.career.support().requested() else {
                return false;
            };
            if super::quest_log_actions::held(state, item as u16) > 0
                && state
                    .career
                    .trade_elder_memories(&mut state.inventory)
                    .is_some()
            {
                handed(state);
            } else {
                play(state, own, actor, asks, Some(item as u16));
            }
            true
        }
        Status::Accepted => {
            let step = &own.steps[state.quest_log.steps_done(own)];
            let (item, count) = step.trade[0];
            if super::quest_log_actions::held(state, item) < count {
                play(state, own, actor, asks, Some(item));
                return true;
            }
            state.fish_take(item, count);
            super::quest_log_actions::handed_over(state, item, count);
            let done = state.quest_log.advance(own);
            let next = own.steps.get(state.quest_log.steps_done(own));
            let next = next.filter(|_| !done).map(|s| s.trade[0].0);
            if done {
                state.battle.push(
                    state.clock.ticks(),
                    Kind::QuestCompleted {
                        id: own.code(),
                        gil: 0,
                    },
                );
                unlock(state, other);
            }
            play(state, own, actor, step.event.unwrap(), next);
            true
        }
    }
}

#[cfg(test)]
#[path = "support_quest_tests.rs"]
mod tests;
