//! Shared finite MP ownership. Preserve the player Aspir routing, including
//! exhausted Some(0) pools; a query never prepares or replenishes resources.
use super::*;

pub(super) fn enemy_mp(s: &State, id: u32) -> Option<u16> {
    if s.maat_opponent(id) {
        Some(s.maat.mp())
    } else if id == crate::nation_mission::finale::SEA_MONKS[1] && s.fountain.active() {
        Some(s.fountain.mp())
    } else if let Some(mp) = s.secret_weapon.mp_for(id) {
        Some(mp)
    } else if let Some(mp) = s.field_magic.mp(id) {
        Some(mp)
    } else if let Some(mp) = s.mixed.control.mp(&s.battle_group.controls, id) {
        Some(mp)
    } else {
        s.battle_magic.mp(id)
    }
}

pub(super) fn drain_enemy_mp(s: &mut State, id: u32, requested: u16) -> u16 {
    if s.maat_opponent(id) {
        s.maat.drain_mp(requested)
    } else if id == crate::nation_mission::finale::SEA_MONKS[1] && s.fountain.active() {
        s.fountain.drain_mp(requested)
    } else if s.secret_weapon.mp_for(id).is_some() {
        s.secret_weapon.drain_mp(id, requested)
    } else if s.field_magic.mp(id).is_some() {
        s.field_magic.drain_mp(id, requested)
    } else if s.mixed.control.mp(&s.battle_group.controls, id).is_some() {
        control_ops!(s).drain_mp(id, requested)
    } else {
        s.battle_magic.drain_mp(id, requested)
    }
}

/// Called inside a staged paid WS transaction, once on admission. Old records
/// without this independent policy retain their existing Round/channel rules.
pub(super) fn commit_recovery(s: &mut State) -> Result<(), String> {
    s.bard_tempo.retire(crate::bard_tempo::Channel::PlayerMelee);
    if s.puppetmaster_auxiliary.adopted() && !s.puppetmaster_auxiliary.commit_use() {
        return Err("Paid weapon skill conflicts with auxiliary recovery".into());
    }
    Ok(())
}
