//! Monsters' pets in the authority (`crate::monster_pets`).
//!
//! A won fight against a master holds its fall (`award_owned_round`); at
//! the start of the next tick, before any fight moves, [`tick`] answers
//! it. A pet that falls with its master ([`Fate::Falls`]) and is fighting
//! the character ends that fight fallen ([`fall_from_fight`]: its body
//! falls and waits for its respawn as any fallen monster's, but its fall
//! pays nothing and fires no defeat rule); one standing out of a fight
//! leaves at once. A pet that stays ([`Fate::Stays`]) fights on and is
//! left behind; once it is out of its fight while its master is down, it
//! leaves without a fall, and once its master stands again (a risen one)
//! it is no longer left behind.
//!
//! Its content forgets a pet that falls or leaves: a Limbus sector's run
//! counts it gone without its rules (`limbus_actions::dismiss`; a reserve
//! pet may be called again when its master fights again). The table names
//! only Limbus's pets; a pet of other content would fall from its fight
//! the same way and keep that content's own standing.
use super::*;
use crate::monster_pets::Fate;

/// Whether monster `id` stands in the area: present, its respawn wait
/// over and up for its content (a Limbus monster fallen to rise again is
/// not).
fn standing(state: &State, id: u32) -> bool {
    state.area.as_ref().is_some_and(|a| a.actor(id).is_some())
        && state.area_combat.available(id)
        && !state.field_dormant(id)
}

/// Whether monster `id` fights the character (its round active).
fn fighting(state: &State, id: u32) -> bool {
    state.round_for_actor(id).is_some_and(|r| r.active())
}

/// Monster `id`'s active fight with the character ends with its fall,
/// paying nothing: no EXP, drop or defeat rule (the reward sites answer
/// only a fight the character's action won). `true` when it fought.
pub(super) fn fall_from_fight(state: &mut State, id: u32) -> Result<bool, String> {
    let Some(mut round) = state.round_for_actor(id).filter(|r| r.active()) else {
        return Ok(false);
    };
    round.enemy_hp = 0;
    round.finish(crate::practice::Outcome::Won);
    store_control_round(state, round)?;
    state.area_combat.resolve(Some(round));
    state.area_motion.resolve_participants(
        state.area.as_deref(),
        &state.area_combat,
        &[Some(round)],
    );
    Ok(true)
}

/// Pet `id` is gone for its content (a Limbus run's).
fn forget(state: &mut State, id: u32) {
    if crate::limbus_sectors::mob(id).is_some() {
        super::limbus_actions::dismiss(state, id);
    }
}

fn log(state: &mut State, line: &'static str) {
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::LimitBreakEvent(line),
    );
}

/// Each tick: the masters' falls held since the last are answered, and the
/// pets left behind leave once out of their fights.
pub(super) fn tick(state: &mut State) -> Result<(), String> {
    for master in state.monster_pets.take_fallen() {
        for (pet, fate) in crate::monster_pets::pets_of(master) {
            let fights = fighting(state, pet);
            if !fights && !standing(state, pet) {
                continue;
            }
            match fate {
                Fate::Falls => {
                    if fall_from_fight(state, pet)? {
                        log(state, "A pet falls with its master!");
                    }
                    forget(state, pet);
                    state.monster_pets.settle(pet);
                }
                Fate::Stays => state.monster_pets.leave_behind(pet),
            }
        }
    }
    let orphans = state.monster_pets.orphans().to_vec();
    for pet in orphans {
        let master = crate::monster_pets::master_of(pet);
        if master.is_some_and(|m| standing(state, m)) {
            state.monster_pets.settle(pet);
            continue;
        }
        if fighting(state, pet) {
            continue;
        }
        if standing(state, pet) {
            forget(state, pet);
            log(state, "A pet leaves its fallen master's side.");
        }
        state.monster_pets.settle(pet);
    }
    Ok(())
}
