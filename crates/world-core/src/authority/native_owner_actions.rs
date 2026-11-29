//! Complete native ownership adapters. Legacy virtual encounters keep their
//! predecessor sparse projection until the checked native policy is used.
use super::*;
use crate::{
    ambient_combat::Roster,
    area::Definition,
    battle_group::Group,
    native_owners::{Body, Context, OwnedBody, Owner, Owners, View},
    poison::Poison,
    practice::{Outcome, Round},
};

fn view<'a>(
    primary: Option<Round>,
    poison: Poison,
    group: &'a Group,
    ambient: &'a Roster,
) -> View<'a> {
    View {
        primary,
        poison,
        group,
        ambient,
    }
}

fn predecessor_rounds(primary: Option<Round>, group: Group, ambient: Roster) -> Vec<Option<Round>> {
    let mut rows = group.rounds(primary).to_vec();
    if ambient.has_rounds() {
        rows.extend(ambient.rounds());
    }
    rows
}

macro_rules! read_queries {
    ($ty:ty) => {
        impl $ty {
            /// Preserves predecessor holes/order only in the explicit unused
            /// branch. A malformed used policy is never treated as absent.
            pub fn try_combat_rounds(&self) -> Result<Vec<Option<Round>>, String> {
                if !self.mixed.owners.used() {
                    return Ok(predecessor_rounds(
                        self.practice,
                        self.battle_group,
                        self.ambient,
                    ));
                }
                Ok(self
                    .native_bodies()?
                    .into_iter()
                    .map(|row| Some(row.body.round))
                    .collect())
            }
            /// Actual native contexts only; this does not manufacture native
            /// references for legacy virtual mentor or Maat practice.
            pub fn native_bodies(&self) -> Result<Vec<OwnedBody>, String> {
                self.mixed.owners.project(view(
                    self.practice,
                    self.poison,
                    &self.battle_group,
                    &self.ambient,
                ))
            }
            pub fn native_body(&self, actor: u32) -> Result<Option<OwnedBody>, String> {
                self.mixed.owners.lookup(
                    view(
                        self.practice,
                        self.poison,
                        &self.battle_group,
                        &self.ambient,
                    ),
                    actor,
                )
            }
            pub fn formation_focus(&self) -> Result<Option<Round>, String> {
                if !self.mixed.owners.used() {
                    return Ok(self.practice);
                }
                self.mixed
                    .owners
                    .formation_primary(self.practice, &self.battle_group)
            }
            pub fn formation_rounds(
                &self,
            ) -> Result<[Option<Round>; crate::battle_group::MAX_OTHERS + 1], String> {
                if !self.mixed.owners.used() {
                    return Ok(self.battle_group.rounds(self.practice));
                }
                self.mixed
                    .owners
                    .formation_rounds(self.practice, &self.battle_group)
            }
        }
    };
}
read_queries!(State);
read_queries!(Checkpoint);

fn validate_context(
    owners: &Owners,
    context: Context<'_>,
    controls: &crate::control_magic::Field,
    overflow: &crate::control_magic::expanded::Overflow,
    control_enabled: bool,
) -> Result<(), String> {
    owners.validate(context)?;
    let rounds: Vec<_> = owners
        .project(context.view)?
        .into_iter()
        .map(|row| Some(row.body.round))
        .collect();
    overflow.validate(controls, control_enabled, &rounds)?;
    owners.validate_poison_with(context.view, |poison| {
        if poison.effect().is_some_and(|effect| {
            overflow
                .buff_for(
                    controls,
                    effect.target.npc_id(),
                    crate::spellbook::Spell::Poison,
                )
                .remaining
                > 0
        }) {
            return Err("Wasp Sting and poison magic cannot stack".into());
        }
        Ok(())
    })
}

impl State {
    /// Exchange actual existing lives only. No source/key recapture or rearm.
    pub fn focus_native_owner(&mut self, actor: u32) -> Result<bool, String> {
        if !self.mixed.owners.used() {
            return Err("Native focus requires its used owner policy".into());
        }
        self.validate_native_owners()?;
        let mut next = self.clone();
        let area = next.area.as_ref().ok_or("Native focus lacks actual area")?;
        let world = (area.binding().scene, area.identity());
        if !next.mixed.owners.focus(
            &mut next.practice,
            &mut next.poison,
            &mut next.battle_group,
            &mut next.ambient,
            actor,
            world,
        )? {
            return Ok(false);
        }
        next.validate_native_owners()?;
        next.health.resting = None;
        next.emote = None;
        next.auto_attack = None;
        *self = next;
        Ok(true)
    }

    pub fn validate_native_owners(&self) -> Result<(), String> {
        self.validate_native_owners_except(None)
    }

    /// Mid-transfer Charm validation: only the authenticated player lease
    /// source may still hold its owner record until the transfer removes it.
    pub(super) fn validate_native_owners_with_lease_source(
        &self,
        source: u32,
    ) -> Result<(), String> {
        if self.pets.player().source_actor() != Some(source) {
            return Err("Native Charm transfer lacks its actual player lease".into());
        }
        self.validate_native_owners_except(Some(source))
    }

    fn validate_native_owners_except(&self, transfer: Option<u32>) -> Result<(), String> {
        if !self.mixed.owners.used() {
            return Ok(());
        }
        let area = self
            .area
            .as_deref()
            .ok_or("Used native owners require their actual loaded area")?;
        validate_context(
            &self.mixed.owners,
            Context {
                view: view(
                    self.practice,
                    self.poison,
                    &self.battle_group,
                    &self.ambient,
                ),
                career: self.career,
                area,
                population: self.area_combat,
                hp: self.health.hp,
                hp_cap: self.resource_caps().hp,
                study: self.dagger_study,
                lease_actors: [
                    self.pets
                        .player()
                        .source_actor()
                        .filter(|actor| Some(*actor) != transfer),
                    self.pets.hostile().source_actor(),
                ],
            },
            &self.battle_group.controls,
            &self.mixed.control,
            self.real_magic.control_enabled(),
        )
    }

    /// Re-resolve the actual owner instead of retaining a sortable overflow
    /// index. Poison belongs to this life, never to the selected player focus.
    pub fn store_native_round(&mut self, round: Round) -> Result<(), String> {
        round.validate_for_cap(self.resource_caps().hp)?;
        round.validate_career(self.career)?;
        let mut owners = self.mixed.owners.clone();
        let mut primary = self.practice;
        let mut poison = self.poison;
        let mut group = self.battle_group;
        let mut ambient = self.ambient;
        store(
            &mut owners,
            &mut primary,
            &mut poison,
            &mut group,
            &mut ambient,
            round,
        )?;
        self.mixed.owners = owners;
        self.practice = primary;
        self.poison = poison;
        self.battle_group = group;
        self.ambient = ambient;
        Ok(())
    }

    /// Only explicit global withdrawal/defeat propagates termination. The
    /// selected outsider's own outcome is not a shared stop instruction.
    pub fn synchronize_native_hp(&mut self, stop: Option<Outcome>) -> Result<(), String> {
        if !self.mixed.owners.used() {
            return Err("Native synchronization requires its used owner policy".into());
        }
        let hp = self.health.hp;
        if hp > self.resource_caps().hp
            || stop.is_some_and(|cause| !matches!(cause, Outcome::Stopped | Outcome::Lost))
            || stop == Some(Outcome::Lost) && hp != 0
            || stop == Some(Outcome::Stopped) && hp == 0
        {
            return Err("Native synchronization has an invalid global cause or HP".into());
        }
        let stop = stop.or((hp == 0).then_some(Outcome::Lost));
        let rows = self.native_bodies()?;
        let mut owners = self.mixed.owners.clone();
        let mut primary = self.practice;
        let mut poison = self.poison;
        let mut group = self.battle_group;
        let mut ambient = self.ambient;
        for row in rows {
            let mut round = row.body.round;
            if round.active() {
                round.sync_character(self.career, hp)?;
                if let Some(cause) = stop {
                    round.finish(cause);
                }
            }
            store(
                &mut owners,
                &mut primary,
                &mut poison,
                &mut group,
                &mut ambient,
                round,
            )?;
        }
        if group.active() {
            owners.formation_transition(
                &mut primary,
                &mut poison,
                &mut group,
                &ambient,
                |group, logical, poison| {
                    group.synchronize(logical, self.career, hp)?;
                    poison.reconcile(Some(*logical));
                    Ok(())
                },
            )?;
        }
        self.mixed.owners = owners;
        self.practice = primary;
        self.poison = poison;
        self.battle_group = group;
        self.ambient = ambient;
        Ok(())
    }

    pub fn transition_formation<T>(
        &mut self,
        operation: impl FnOnce(&mut Group, &mut Round, &mut Poison) -> Result<T, String>,
    ) -> Result<T, String> {
        self.mixed.owners.formation_transition(
            &mut self.practice,
            &mut self.poison,
            &mut self.battle_group,
            &self.ambient,
            operation,
        )
    }
}

impl Checkpoint {
    /// A checkpoint retains population identity, not the source Definition.
    /// Restore/Host must supply the actual loaded definition explicitly.
    pub fn validate_native_owners(&self, area: &Definition) -> Result<(), String> {
        if !self.mixed.owners.used() {
            return Ok(());
        }
        if self.area_identity != area.identity() {
            return Err("Native checkpoint differs from its actual loaded area".into());
        }
        validate_context(
            &self.mixed.owners,
            Context {
                view: view(
                    self.practice,
                    self.poison,
                    &self.battle_group,
                    &self.ambient,
                ),
                career: self.career,
                area,
                population: self.area_combat,
                hp: self.health.hp,
                hp_cap: checkpoint_resource_caps(self).hp,
                study: self.dagger_study,
                lease_actors: [
                    self.pets.player().source_actor(),
                    self.pets.hostile().source_actor(),
                ],
            },
            &self.battle_group.controls,
            &self.mixed.control,
            self.real_magic.control_enabled(),
        )
    }
}

fn store(
    owners: &mut Owners,
    primary: &mut Option<Round>,
    poison: &mut Poison,
    group: &mut Group,
    ambient: &mut Roster,
    mut round: Round,
) -> Result<(), String> {
    let current = owners
        .lookup(
            view(*primary, *poison, group, ambient),
            round.opponent.npc_id(),
        )?
        .ok_or("Native writeback has no actual current owner")?;
    if current.body.round.enemy_reference() != round.enemy_reference() {
        return Err("Native writeback changes its current definition".into());
    }
    let mut target_poison = current.body.poison;
    if current.owner != Owner::Practice {
        round.park_player();
    }
    target_poison.reconcile(Some(round));
    owners.store(
        primary,
        poison,
        group,
        ambient,
        current.owner,
        Body {
            round,
            poison: target_poison,
        },
    )
}

#[cfg(test)]
mod tests;
