//! Maat's own events in Ru'Lude Gardens for the limit breaks to level 75 (the
//! event ids and their parameters are LandSandBoat's, scripts/quests/jeuno
//! LB01 to LB05, read as a behaviour reference): each offer, reminder and
//! completion plays the install's scene, the engine's page stays under it with
//! what is still needed.
use super::*;
use crate::event_answer::{Keeps, Otherwise, Pending};
use crate::limit_break::{clouds, crests, mountains, stars};

const ZONE: u16 = 243;
/// The Kindred's Seal named in the hints of Riding on the Clouds.
const KINDREDS_SEAL: i32 = 1127;

/// The offer, reminder and completion events of a limit break quest.
fn events(quest: u32) -> [u16; 3] {
    match quest {
        mountains::QUEST_ID => [82, 83, 84],
        crests::QUEST_ID => [85, 86, 87],
        clouds::QUEST_ID => [88, 89, 90],
        _ => [79, 80, 81],
    }
}

/// Maat was spoken to. `event`: what the visit did (the quest, and whether it
/// was completed). The materials of the first quest are taken from the bag,
/// and a won duel is reported, as he is spoken to.
pub(super) fn talk(
    state: &mut State,
    before: crate::limit_break::Progress,
    mut event: Option<(u32, bool)>,
    stars_accepted: bool,
) {
    let now = state.clock.ticks();
    let first = crate::limit_break::QUEST_ID;
    if event.is_none() && state.limit_break.accepted() {
        let mut career = state.career;
        let mut bag = state.inventory;
        if state.limit_break.hand_in(&mut career, &mut bag) == Ok(true) {
            (state.career, state.inventory) = (career, bag);
            for item in crate::limit_break::ITEMS {
                super::quest_log_actions::handed_over(state, item as u16, 1);
            }
            state.battle.push(
                now,
                crate::battle::Kind::QuestCompleted { id: first, gil: 0 },
            );
            event = Some((first, true));
        }
    }
    if let Some((quest, completed)) = event {
        let [offer, _, done] = events(quest);
        if completed {
            return show(state, done, [0; 8]);
        }
        let params = hints(state.limit_break.clouds);
        show(state, offer, params);
        state.event_answer = state.resident_talk.map(|cue| Pending {
            zone: ZONE,
            event: offer,
            serial: cue.serial,
            actor: crate::limit_break::MAAT,
            keeps: Keeps::Is(1),
            otherwise: Otherwise::LimitBreak {
                before: Box::new(before),
            },
        });
        return;
    }
    let job = state.career.main().map_or(0, |j| j as i32);
    let one = [job, 0, 0, 0, 0, 0, 0, 0];
    let l = state.limit_break;
    if state.stars_available && state.stars.enabled() && l.clouds.completed() {
        if stars_accepted {
            return show(state, 92, one);
        }
        if state.stars.phase() == stars::Phase::Won {
            let mut career = state.career;
            if state.stars.report(&mut career) == Ok(true) {
                state.career = career;
                state.battle.push(
                    now,
                    crate::battle::Kind::QuestCompleted {
                        id: stars::QUEST_ID,
                        gil: 0,
                    },
                );
                return show(state, 93, one);
            }
        }
        if state.stars.completed() {
            return show(state, 78, one);
        }
        if state.stars.phase() == stars::Phase::Invited {
            return show(state, 63, one);
        }
        if state.stars.accepted() {
            return show(state, 91, one);
        }
        return no_business(state);
    }
    let quest = l.current_quest();
    let under_way = match quest {
        mountains::QUEST_ID => l.mountains.accepted(),
        crests::QUEST_ID => l.crests.accepted(),
        clouds::QUEST_ID => l.clouds.accepted(),
        _ => l.accepted(),
    };
    if under_way {
        show(state, events(quest)[1], hints(l.clouds));
    } else {
        no_business(state);
    }
}

/// His line to somebody he has nothing for (LandSandBoat's default action).
fn no_business(state: &mut State) {
    let serial = state.resident_talk.map_or(1, |c| c.serial + 1);
    state.resident_talk = Some(crate::lsb_talk::Cue {
        zone: ZONE,
        actor: crate::limit_break::MAAT,
        show: crate::lsb_talk::Show::Text { message: 10393 },
        serial,
    });
}

/// The four people of Riding on the Clouds as its events take them: which of
/// each group's eight, 8 for one already found (their stone in hand).
fn hints(c: clouds::Progress) -> [i32; 8] {
    if !c.accepted() {
        return [0; 8];
    }
    let mut p = [0; 8];
    for (group, v) in p.iter_mut().take(4).enumerate() {
        *v = if c.has(group) {
            8
        } else {
            i32::from(c.option(group))
        };
    }
    p[4] = KINDREDS_SEAL;
    p
}

fn show(state: &mut State, event: u16, params: [i32; 8]) {
    super::quest_log_actions::play_with(state, ZONE, crate::limit_break::MAAT, event, params);
}

/// The offer was turned down: the quest is still to be had.
pub(super) fn decline(state: &mut State, before: crate::limit_break::Progress) {
    state.limit_break = before;
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::LimitBreakEvent("You turned Maat down. Speak to him again to accept."),
    );
    if let Some(npc) = state
        .npcs
        .iter_mut()
        .find(|n| n.id == crate::limit_break::MAAT)
    {
        npc.pages = before.pages_at(state.career, state.inventory, state.clock);
    }
}
