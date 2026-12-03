//! Monsters' regen and their rest out of a fight (`crate::monster_regen`)
//! in the authority.
//!
//! Each tick, after the fights begun since the last one adopt the
//! session's HP rate, [`tick`] tells the session's record which monsters
//! fight and with how much HP: a monster that left its fight rests (its HP
//! kept, a tenth of its most regained every 10 seconds) and fights again
//! with the HP it has then; at each 3-second beat a monster with a regen
//! row regains its HP, in a fight or at rest, unless its cut is met. The
//! authority's won fight tells the record of a fall
//! (`monster_regen::Session::fell`).
use super::*;
use crate::monster_regen::{Seen, BEAT_TICKS};

/// Monster `id`'s HP in each live fight against it becomes `hp(round)`
/// (at least 1, at most its most).
fn set_hp(state: &mut State, id: u32, hp: impl Fn(&crate::practice::Round) -> u16) {
    let set = |r: &mut crate::practice::Round| {
        if r.opponent.npc_id() != id || !r.active() || r.enemy_hp == 0 {
            return;
        }
        r.enemy_hp = hp(r).clamp(1, r.max_hp().max(1));
    };
    if let Some(r) = state.practice.as_mut() {
        set(r);
    }
    state.battle_group.others_mut().for_each(set);
    state.ambient.others_mut().for_each(set);
}

/// One tick.
pub(super) fn tick(state: &mut State) {
    let now = state.clock.ticks();
    let Ok(rounds) = state.try_combat_rounds() else {
        return;
    };
    let mut fighting: Vec<Seen> = Vec::new();
    for r in rounds
        .iter()
        .flatten()
        .filter(|r| r.active() && matches!(r.opponent, crate::practice::Opponent::Area(_)))
    {
        let id = r.opponent.npc_id();
        if fighting.iter().any(|f| f.id == id) {
            continue;
        }
        fighting.push(Seen {
            id,
            hp: r.enemy_hp,
            max: r.max_hp(),
            percent: r.hp_percent(),
        });
    }
    // A fight begun while the monster rested: it fights with the HP it
    // has.
    let hour = (state.clock.calendar().game_minute / 60) as u8;
    let begun = state.monster_regen.tick(now, hour, &fighting);
    for &(id, hp) in &begun {
        set_hp(state, id, |_| hp);
    }
    if !now.is_multiple_of(BEAT_TICKS) {
        return;
    }
    // The beat: the fighting monsters' regen.
    for f in fighting {
        if f.hp == 0 || f.hp >= f.max || begun.iter().any(|(id, _)| *id == f.id) {
            continue;
        }
        let amount = state.monster_regen.regen(f.id, f.max, f.percent, hour);
        if amount > 0 {
            set_hp(state, f.id, |r| r.enemy_hp.saturating_add(amount));
        }
    }
}
