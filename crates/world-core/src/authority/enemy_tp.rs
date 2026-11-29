//! Shared access to existing native enemy caches and actual typed pet TP.
//! An adopted native TP book is authoritative for every actor it holds a row
//! for; other actors keep their exact single-source caches.
use super::*;
use crate::pets::{Recipient, Target};

fn book<T>(
    state: &mut State,
    operation: impl FnOnce(
        &mut crate::native_tp::Book,
        crate::native_tp::Context<'_>,
    ) -> Result<T, String>,
) -> Result<T, String> {
    let area = state
        .area
        .as_ref()
        .ok_or("Native TP book lacks its actual area")?;
    let world = (area.binding().scene, area.identity());
    let rounds = state.try_combat_rounds()?;
    operation(
        &mut state.mixed.tp,
        crate::native_tp::Context {
            world,
            owners: &rounds,
        },
    )
}

pub(super) fn amount(state: &State, target: Target) -> u16 {
    match target {
        Target::Enemy(id) => {
            if let Some(tp) = puppetmaster_trial_runtime_actions::owner_tp(state, id) {
                return tp;
            }
            let Some(area) = state.area.as_ref() else {
                return 0;
            };
            if !state
                .round_for_actor(id)
                .is_some_and(|r| r.active() && r.enemy_hp > 0)
            {
                return 0;
            }
            if let Some(tp) = state.mixed.tp.amount(id) {
                return tp;
            }
            if crate::samurai::tracks_enemy_tp(state.career) {
                state.samurai.enemy_tp(area.binding().scene, id)
            } else {
                state.dark_magic.enemy_tp(area.binding().scene, id)
            }
        }
        Target::Friendly(r @ Recipient::HostilePet { .. }) if state.pets.hostile().admits(r) => {
            state.pets.hostile().tp()
        }
        Target::Friendly(r @ Recipient::PlayerPet { .. }) if state.pets.player().admits(r) => {
            state.pets.player().tp()
        }
        _ => 0,
    }
}

pub(super) fn add(state: &mut State, target: Target, value: u16) -> Result<(), String> {
    if value == 0 {
        return Ok(());
    }
    match target {
        Target::Enemy(id) => {
            if puppetmaster_trial_runtime_actions::credit_owner_tp(state, id, value).is_some() {
                return Ok(());
            }
            let Some(scene) = state.area.as_ref().map(|a| a.binding().scene) else {
                return Ok(());
            };
            if !state
                .round_for_actor(id)
                .is_some_and(|r| r.active() && r.enemy_hp > 0)
            {
                return Ok(());
            }
            if state.mixed.tp.amount(id).is_some() {
                book(state, |tp, context| tp.credit(context, id, value))?;
                return Ok(());
            }
            state
                .samurai
                .record_enemy_tp(state.career, scene, id, value);
            if dark_knight_tracks_tp(state.career) {
                state.dark_magic.record_enemy_tp(scene, id, value);
            }
        }
        Target::Friendly(r @ Recipient::HostilePet { .. }) if state.pets.hostile().admits(r) => {
            state.pets.hostile_mut().grant_tp(value);
        }
        Target::Friendly(r @ Recipient::PlayerPet { .. }) if state.pets.player().admits(r) => {
            state.pets.player_mut().grant_tp(value);
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn drain(state: &mut State, target: Target, requested: u16) -> Result<u16, String> {
    let taken = requested.min(amount(state, target));
    if taken == 0 {
        return Ok(0);
    }
    match target {
        Target::Enemy(id) => {
            if let Some(actual) =
                puppetmaster_trial_runtime_actions::drain_owner_tp(state, id, taken)
            {
                return Ok(actual);
            }
            if state.mixed.tp.amount(id).is_some() {
                return book(state, |tp, context| tp.drain(context, id, taken));
            }
            let scene = state
                .area
                .as_ref()
                .ok_or("Native enemy TP lacks its scene")?
                .binding()
                .scene;
            if state.samurai.enemy_tp(scene, id) > 0 {
                state.samurai.drain_enemy_tp(taken);
            }
            let mirrored = state.dark_magic.spend_enemy_tp(scene, id);
            if mirrored > taken {
                state
                    .dark_magic
                    .record_enemy_tp(scene, id, mirrored - taken);
            }
        }
        Target::Friendly(Recipient::HostilePet { .. }) => {
            state.pets.hostile_mut().spend_tp(taken);
        }
        Target::Friendly(Recipient::PlayerPet { .. }) => {
            state.pets.player_mut().spend_tp(taken);
        }
        _ => return Ok(0),
    }
    Ok(taken)
}

/// Existing scripted WS cadence remains authored; a real WS consumes the
/// matching bounded pool in both existing views without inventing TP.
pub(super) fn spend_native(state: &mut State, scene: u64, id: u32) -> Result<u16, String> {
    if let Some(actual) = puppetmaster_trial_runtime_actions::drain_owner_tp(state, id, 3000) {
        return Ok(actual);
    }
    if state.mixed.tp.amount(id).is_some() {
        return book(state, |tp, context| tp.spend_all(context, id));
    }
    let tracked = state.samurai.enemy_tp(scene, id);
    if tracked > 0 {
        state.samurai.drain_enemy_tp(tracked);
    }
    Ok(tracked.max(state.dark_magic.spend_enemy_tp(scene, id)))
}
