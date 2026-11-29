//! Shared named sleep consumers. BFX retains song duration and life ownership.
use super::*;
use crate::{
    bard_catalog::Family,
    bard_music::{Key, Origin},
    pets::{Recipient, Status, Target},
    spellbook::Spell,
};
fn is_sleep(spell: Spell) -> bool {
    matches!(
        spell,
        Spell::Sleep | Spell::Sleepga | Spell::SleepII | Spell::SleepgaII | Spell::Repose
    )
}
fn strong_sleep(spell: Spell) -> bool {
    matches!(spell, Spell::SleepII | Spell::SleepgaII | Spell::Repose)
}
fn song_key(s: &State, target: Target) -> Option<Key> {
    if !s.bard_sleep_available {
        return None;
    }
    s.bard_effects.expanded(&s.mixed.bard).keys().find(|key| {
        key.target == target
            && s.bard_effects.expanded(&s.mixed.bard).sleep(*key) > 0
            && bard_hostile_actions::live(s, *key)
    })
}
pub(super) fn lullaby_active(s: &State, target: Target) -> bool {
    song_key(s, target).is_some()
}
impl State {
    pub fn native_asleep(&self, id: u32) -> bool {
        self.mixed.control.asleep(&self.battle_group.controls, id)
            || song_key(self, Target::Enemy(id)).is_some()
    }
}
impl Authority {
    pub fn with_bard_sleep_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Bard sleep before creation or restore".into());
        }
        if available {
            if !self.state.bard_available || !self.state.bard_hostile_available {
                return Err("Bard sleep requires every primitive and hostile policy".into());
            }
            crate::bard_sleep::validate_definition()?;
        }
        self.state.bard_sleep_available = available;
        Ok(self)
    }
    /// Horde Lullaby resolves the complete radius/LOS census as one atomic
    /// batch. Packaged sleep policies that predate it keep Horde gated.
    pub fn with_bard_horde_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Horde Lullaby before creation or restore".into());
        }
        if available && !self.state.bard_sleep_available {
            return Err("Horde Lullaby requires the Bard sleep policy".into());
        }
        self.state.bard_horde_available = available;
        Ok(self)
    }
    /// Elegy: live attack-speed cadence plus captured spell-recovery. Packaged
    /// enfeebling policies that predate it keep Elegy gated.
    pub fn with_bard_elegy_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Elegy before creation or restore".into());
        }
        if available && !self.state.bard_enfeebling_available {
            return Err("Elegy requires the Bard enfeebling policy".into());
        }
        self.state.bard_elegy_available = available;
        Ok(self)
    }
}
pub(super) fn pet_asleep(s: &State, pet: crate::pets::State) -> bool {
    pet.remaining(Status::Sleep) > 0
        || pet
            .recipient()
            .is_some_and(|r| song_key(s, Target::Friendly(r)).is_some())
}
pub(super) fn pet_blocked(s: &State, pet: crate::pets::State) -> bool {
    pet.blocked() || pet_asleep(s, pet)
}
pub(super) fn sleep_blocked(s: &State, target: Target, spell: Spell) -> bool {
    is_sleep(spell) && !strong_sleep(spell) && song_key(s, target).is_some()
}
pub(super) fn sleep_landed(s: &mut State, target: Target, spell: Spell, applied: bool) {
    if applied && strong_sleep(spell) {
        wake_target(s, target, 1);
    }
}
pub(super) fn wake_target(s: &mut State, target: Target, actual: u16) {
    if actual == 0 {
        return;
    }
    if let Some(key) = song_key(s, target) {
        bard_fx!(s).wake(key);
    }
}
pub(super) fn direct_heal(s: &mut State, target: Target, actual: u16) {
    if !s.bard_sleep_available || actual == 0 {
        return;
    }
    wake_target(s, target, actual);
    match target {
        Target::Enemy(id) => control_ops!(s).clear_family(id, Spell::Sleep),
        Target::Friendly(r) if s.pets.player().admits(r) => {
            s.pets.player_mut().clear_status(Status::Sleep);
        }
        Target::Friendly(r) if s.pets.hostile().admits(r) => {
            s.pets.hostile_mut().clear_status(Status::Sleep);
        }
        _ => {}
    }
}
pub(super) fn lullaby_blocked(s: &State, target: Target) -> bool {
    match target {
        Target::Enemy(id) => s.native_asleep(id),
        Target::Friendly(r @ Recipient::HostilePet { .. }) => {
            pet_offense::recipient_pet(s, r).is_none_or(|p| pet_asleep(s, p))
        }
        _ => true,
    }
}
pub(super) fn applied(s: &mut State, target: Target) -> Result<(), String> {
    match target {
        Target::Enemy(id) => {
            let recovery = crate::campaign_timing::enemy_recovery(s.career);
            let mut round = s
                .round_for_actor(id)
                .ok_or("Lullaby lost its actual native body")?;
            round.interrupt_enemy_swing(recovery);
            store_control_round(s, round)?;
            pet_actions::cancel_enemy_cast(s, id);
            if let Some(event) = s.secret_weapon.interrupt_actor(id) {
                s.battle
                    .push(s.clock.ticks(), crate::battle::Kind::SecretWeapon(event));
            }
            if id == crate::puppetmaster_trial::MENTOR_ACTOR {
                s.puppetmaster_trial.boss.cancel_owner();
            }
        }
        Target::Friendly(r @ Recipient::HostilePet { .. }) => pet_actions::cancel_bard_sleep(s, r)?,
        _ => return Err("Player Lullaby lacks a hostile recipient".into()),
    }
    Ok(())
}
/// Origins at an HP baseline prevent an earlier hit from waking a new sleep.
pub(super) fn origins(s: &State) -> Vec<(Key, Origin)> {
    s.bard_effects
        .expanded(&s.mixed.bard)
        .harmful_effects()
        .filter(|(_, song, _)| crate::bard_catalog::definition(*song).family == Family::Lullaby)
        .map(|(key, _, origin)| (key, origin))
        .collect()
}
pub(super) fn existed_at(s: &State, id: u32, before: &[(Key, Origin)]) -> bool {
    origins(s)
        .into_iter()
        .find(|(k, _)| k.target == Target::Enemy(id))
        .is_none_or(|entry| before.contains(&entry))
}
pub fn validate_bard_sleep_checkpoint(cp: &Checkpoint, horde: bool) -> Result<(), String> {
    if !horde
        && cp
            .bard_runtime
            .pending(crate::bard_music::Source::Player)
            .is_some_and(|p| p.quote.song.native() == crate::bard_sleep::HORDE)
    {
        return Err("Saved Horde Lullaby requires its census policy; preserve save".into());
    }
    for (key, song, _) in cp
        .bard_effects
        .expanded(&cp.mixed.bard)
        .harmful_effects()
        .filter(|(_, song, _)| crate::bard_catalog::definition(*song).family == Family::Lullaby)
    {
        if song.native() != crate::bard_sleep::FOE
            && !(horde && song.native() == crate::bard_sleep::HORDE)
        {
            return Err("Saved Lullaby requires its census policy; preserve save".into());
        }
        match key.target {
            Target::Enemy(id) => {
                if cp.mixed.control.asleep(&cp.battle_group.controls, id)
                    || cp
                        .combat_rounds()
                        .into_iter()
                        .flatten()
                        .any(|r| r.opponent.npc_id() == id && r.enemy_swing.is_some())
                    || id == crate::puppetmaster_trial::MENTOR_ACTOR
                        && cp.puppetmaster_trial.boss.owner_pending().is_some()
                    || cp.field_magic.casting(id).is_some()
                    || cp.battle_magic.casting(id).is_some()
                    || cp
                        .maat
                        .job()
                        .is_some_and(|j| crate::limit_break::stars::maat_actor(j) == id)
                        && cp.maat.casting().is_some()
                {
                    return Err(
                        "Saved Lullaby conflicts with native sleep or uncanceled work".into(),
                    );
                }
            }
            Target::Friendly(r @ Recipient::HostilePet { .. }) => {
                let pet = cp.pets.hostile();
                if !pet.admits(r) || pet.remaining(Status::Sleep) > 0 || pet.pending().is_some() {
                    return Err("Saved Lullaby conflicts with PET sleep or uncanceled work".into());
                }
            }
            _ => return Err("Saved Lullaby has no qualified hostile consumer".into()),
        }
    }
    Ok(())
}
