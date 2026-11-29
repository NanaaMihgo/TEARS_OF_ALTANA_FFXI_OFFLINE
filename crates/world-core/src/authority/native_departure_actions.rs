//! Departure settlement for used native owners: travel, warp, spell travel,
//! home return or recovery leave the area exactly once. Every live body ends
//! Stopped (population recovery and home withdrawal), its effects retire, and
//! all owner records leave. The used-empty history persists and is carried by
//! the mixed envelope. No reward, refund or new life is created.
use super::*;
use crate::{native_owners::Owner, practice::Outcome};

impl State {
    /// Staged and atomic. Unused policy is untouched. Idempotent: a departed
    /// used-empty history only re-validates.
    pub fn depart_native(&mut self) -> Result<(), String> {
        if !self.mixed.used() {
            return Ok(());
        }
        let mut next = Box::new(self.clone());
        if next.mixed.owners.used() {
            depart_in_place(&mut next)?;
        } else {
            // Legacy bodies keep their predecessor departure; only the
            // world-bound native TP book departs explicitly.
            next.mixed.tp.depart();
        }
        *self = *next;
        Ok(())
    }
}

fn depart_in_place(s: &mut State) -> Result<(), String> {
    s.validate_native_owners()?;
    let rows = s.native_bodies()?;
    if rows.iter().any(|row| {
        matches!(
            row.owner,
            Owner::FormationPrimary | Owner::FormationOther(_)
        )
    }) || s.battle_group.active()
    {
        return Err("Leave the scripted formation through its own lifecycle first".into());
    }
    let area = s
        .area
        .as_ref()
        .ok_or("Native departure requires its actual area")?
        .clone();
    let mut ended = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut round = row.body.round;
        if round.active() {
            round.finish(Outcome::Stopped);
            s.store_native_round(round)?;
        }
        s.area_combat.resolve(Some(round));
        ended.push(Some(round));
    }
    s.area_motion
        .resolve_participants(Some(&area), &s.area_combat, &ended);
    s.validate_native_owners()?;
    // Retire effects while every owner still authenticates its records.
    for row in &rows {
        native_retirement_actions::retire_target(s, row.body.actor())?;
    }
    for row in &rows {
        let actor = row.body.actor();
        match row.owner {
            Owner::AmbientLegacy(_) => {
                s.ambient
                    .take_body(actor)
                    .ok_or("Missing actual legacy departure body")?;
            }
            Owner::AmbientOverflow(_) => {
                if !s.mixed.owners.retire(actor) {
                    return Err("Missing actual overflow departure body".into());
                }
            }
            Owner::Practice => {
                s.practice = None;
                s.poison = Default::default();
            }
            Owner::FormationPrimary | Owner::FormationOther(_) => unreachable!(),
        }
    }
    s.mixed.owners.depart();
    s.mixed.tp.depart();
    s.auto_attack = None;
    s.selected_target = None;
    let rounds = s.try_combat_rounds()?;
    if rounds.iter().flatten().next().is_some() {
        return Err("Native departure left an actual combat body".into());
    }
    s.mixed
        .control
        .reconcile(&mut s.battle_group.controls, &rounds)?;
    s.validate_native_owners()
}

#[cfg(test)]
mod tests;
