//! Field monsters that rise again (`crate::field_reraise`) in the
//! authority, and the Sea's called Ix'aern (`crate::sea::reraise`), whose
//! fall is answered the same way (a rising fall is no Sea defeat: he stays
//! called).
//!
//! A won fight against a field monster with a reraise rule draws whether
//! the fall raises it ([`fall`]); a rising fall pays the fight's EXP and
//! nothing more (no drop, as LandSandBoat; no seal, defeat rule or count:
//! ENGINE-AUTHORED, as a Limbus sector's rising fall). Once the rule's wait
//! is over the body's respawn wait ends ([`tick`]), and when it is back it
//! rises where it fell and is set on the character
//! (`reraise_actions::rise`).
use super::*;

/// The draw of a fall of `id` (the session's own seed: the tick, the wins
/// and the monster).
fn roll(state: &State, id: u32) -> u64 {
    (state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(23)
        ^ u64::from(id).rotate_left(47))
        >> 11
}

/// Field monster `id` fell in a won fight: `true` when the fall raises it
/// (its rise is then under way, and the fall is no defeat).
pub(super) fn fall(state: &mut State, id: u32) -> bool {
    let Some(rule) = crate::field_reraise::rule(id).or_else(|| {
        // The Sea's called Ix'aern while he stands (`crate::sea::reraise`).
        crate::sea::reraise(id).filter(|_| super::sea_actions::up(state, id))
    }) else {
        return false;
    };
    let at = Some(state.area_actor_position(id))
        .filter(|p| p.is_finite())
        .or_else(|| crate::field_spawns::spawn(id).map(|s| s.home))
        .or_else(|| crate::quest_spawns::spawn(id).map(|s| s.at))
        .unwrap_or(state.player.position);
    let (roll, now) = (roll(state, id), state.clock.ticks());
    state.field_rises.fall(id, rule, roll, now, at)
}

/// The rises due: a body still in its respawn wait ends it, and a body
/// back from its fall rises where it fell, set on the character.
pub(super) fn tick(state: &mut State) {
    let due = state.field_rises.due(state.clock.ticks());
    for (id, at, hp) in due {
        if state.area_combat.wake(id) {
            continue;
        }
        if !super::reraise_actions::ready(state, id) {
            continue;
        }
        state.field_rises.rose(id);
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("A fallen foe rises again!"),
        );
        super::reraise_actions::rise(state, id, Some(at), hp);
    }
}
