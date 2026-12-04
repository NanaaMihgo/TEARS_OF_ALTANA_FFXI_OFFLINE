//! Monsters that rise again (`crate::monster_reraise`) in the authority.
//!
//! Content keeps its own count of a monster's rises and its wait (a
//! Limbus sector's run does); once the wait is over and the body is back
//! from its fall ([`ready`]), [`rise`] stands it where it fell, sets it on
//! the character by the engine's admission rules and gives it its rule's
//! share of HP. It cannot act for 3 seconds as it rises
//! (`crate::monster_reraise::STUN_TICKS`: no swing, move, TP move or
//! spell, as LandSandBoat's `stun(3000)`). ENGINE-AUTHORED: a body stands where it fell only within
//! the roam leash of its home (`area_motion::ROAM_LEASH`, as a roaming
//! monster may stand), else at its home; one the admission rules refuse
//! stands without fighting.
use super::*;

/// Whether fallen body `id` may rise now: in the area, in no active fight
/// (its finished one may remain the character's last), its respawn wait
/// over and its pose ready.
pub(super) fn ready(state: &State, id: u32) -> bool {
    state.area.as_ref().is_some_and(|a| a.actor(id).is_some())
        && !state.round_for_actor(id).is_some_and(|r| r.active())
        && state.area_combat.available(id)
        && state
            .area_motion
            .pose(id)
            .is_none_or(|p| p.phase == crate::area_motion::Phase::Ready)
}

/// Body `id` rises: it stands at `at` (engine frame, on floor; its home
/// when `None` or beyond the roam leash), is set on the character and
/// fights at `hp` percent of its HP. `true` when it was set on the
/// character.
pub(super) fn rise(state: &mut State, id: u32, at: Option<Vec3>, hp: u8) -> bool {
    // It cannot act for 3 seconds as it rises (LandSandBoat's stun).
    state.rising.rose(id, state.clock.ticks());
    let home = state
        .area
        .as_ref()
        .and_then(|a| a.actor(id))
        .map(|a| a.home);
    if let (Some(at), Some(home)) = (at, home) {
        if at.xz().distance(home.xz()) <= crate::area_motion::ROAM_LEASH
            && state.area_motion.place_ready(id, at)
        {
            if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == id) {
                npc.position = at;
            }
        }
    }
    if state.health.hp == 0 || state.round_for_actor(id).is_some_and(|r| r.active()) {
        return false;
    }
    if !super::aggro_actions::admit(state, id, 0) {
        return false;
    }
    share_hp(state, id, hp);
    true
}

/// Monster `id`'s fight with the character starts at `hp` percent of its
/// HP (after the session's HP rate is adopted; 100 leaves it whole).
pub(super) fn share_hp(state: &mut State, id: u32, hp: u8) {
    if hp >= 100 {
        return;
    }
    let rules = state.session_rules;
    let share = |r: &mut crate::practice::Round| {
        if r.opponent.npc_id() != id || !r.active() {
            return;
        }
        if r.hp_percent() == 0 {
            r.adopt_hp_percent(rules.hp_percent(r.notorious()));
        }
        r.enemy_hp = (u32::from(r.max_hp()) * u32::from(hp) / 100)
            .clamp(1, u32::from(r.max_hp().max(1))) as u16;
    };
    if let Some(r) = state.practice.as_mut() {
        share(r);
    }
    state.battle_group.others_mut().for_each(share);
    state.ambient.others_mut().for_each(share);
}
