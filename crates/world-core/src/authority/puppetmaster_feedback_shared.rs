//! Parent-owned bridges from existing master actions into target-local PFD windows.
use super::*;
use crate::spellbook::Spell;
use crate::{
    pets::{Recipient, Target},
    puppetmaster_feedback::{Key, WsToken},
};
#[derive(Clone, Copy)]
pub(super) struct MasterTarget {
    source: Key,
    target: Key,
    stringing_issue: u32,
}
pub(super) fn capture_master_target(
    s: &mut State,
    target: Target,
) -> Result<Option<MasterTarget>, String> {
    if !s.puppetmaster_feedback.adopted() {
        return Ok(None);
    }
    let source = puppetmaster_feedback_actions::key(s, Target::Friendly(Recipient::Player))?
        .ok_or("PFD master source is not live")?;
    let target =
        puppetmaster_feedback_actions::key(s, target)?.ok_or("PFD master target is not live")?;
    // Capture the admitted selected primary before a finishing hit can retire
    // it. This query awards nothing and retains no client-supplied receipt.
    let study = s.puppetmaster_stringing.stage() == crate::puppetmaster_stringing::Stage::Studying
        && s.career.main() == Some(crate::jobs::Job::Puppetmaster)
        && crate::melee_skills::career_level(s.career) >= crate::puppetmaster_stringing::MIN_LEVEL
        && s.inventory.equipped(crate::loadout::Slot::Main)
            == Some(crate::inventory::Item::InfernoClaws)
        && s.inventory.count(crate::inventory::Item::InfernoClaws) == 1
        && match target.target {
            Target::Enemy(id) => s.round_for_actor(id).is_some_and(|r| {
                r.active()
                    && r.enemy_reference().is_some()
                    && r.reward() > 0
                    && !s.maat_opponent(id)
                    && !s.puppetmaster_trial_owner(id)
            }),
            _ => false,
        };
    Ok(Some(MasterTarget {
        source,
        target,
        stringing_issue: if study {
            s.puppetmaster_stringing.issue_serial()
        } else {
            0
        },
    }))
}
pub(super) fn landed_master(
    s: &mut State,
    keys: Option<MasterTarget>,
    id: crate::weapon_skills::Id,
    actual: u16,
    contact: bool,
) -> Result<(), String> {
    if let Some(captured) = keys.filter(|_| contact) {
        let event = s.clock.ticks().saturating_add(1);
        let chain = puppetmaster_feedback_actions::landed_ws(
            s,
            captured.source,
            captured.target,
            WsToken::Master(id),
            actual,
            event,
        )?;
        if actual > 0
            && captured.stringing_issue > 0
            && captured.stringing_issue == s.puppetmaster_stringing.issue_serial()
            && id.family() == crate::melee_skills::Skill::HandToHand
        {
            s.puppetmaster_stringing.credit(event, chain);
        }
    }
    Ok(())
}
pub(super) fn burst(
    s: &State,
    target: Target,
    spell: Spell,
) -> Option<(crate::skillchains::Chain, u16)> {
    if s.puppetmaster_feedback.adopted() {
        return puppetmaster_feedback_actions::burst(s, s.pfd_key(target)?, spell);
    }
    match target {
        Target::Enemy(_) => s
            .skillchains
            .burst(spell)
            .map(|c| (c, s.skillchains.links())),
        Target::Friendly(r) => [s.pets.player(), s.pets.hostile()]
            .into_iter()
            .find(|p| p.admits(r))
            .and_then(|p| Some((s.pet_effects.burst(p, spell)?, s.pet_effects.links(p)))),
    }
    .map(|(chain, links)| (chain, burst_percent(s, target, spell, links)))
}
/// What a burst of `spell` on `target` does, in 100: by the target's rank,
/// one lower while the skillchain's window is open, and the chain's length.
pub(super) fn burst_percent(s: &State, target: Target, spell: Spell, links: u8) -> u16 {
    let id = match target {
        Target::Enemy(id) => Some(id),
        Target::Friendly(r) => [s.pets.player(), s.pets.hostile()]
            .into_iter()
            .find(|p| p.admits(r))
            .and_then(|p| p.source_actor()),
    };
    let rank = id
        .zip(crate::magic_hit::spell(spell as u16))
        .map_or(0, |(id, row)| {
            crate::magic_hit::element_rank(id, row.element)
        });
    crate::magic_hit::burst_percent(crate::magic_hit::chained(rank), links)
}
/// Retirement cancels paid master channels without refund before an ID is reused.
pub(super) fn retire_master_target(s: &mut State, target: Target) {
    let bound: Vec<_> = s
        .pets
        .cast_bindings()
        .filter(|b| Target::Friendly(b.recipient) == target)
        .map(|b| b.caster)
        .collect();
    for caster in bound {
        pet_offense::cancel_channel(s, caster);
    }
    if let Target::Enemy(id) = target {
        if s.projectile.pending().is_some_and(|p| p.target == id) {
            s.projectile.cancel();
            s.ranged_weapon_skill.clear();
            s.ranger.clear_channel();
            s.samurai.clear_payment();
            s.dragoon.cancel_master();
        }
        if s.real_magic
            .cast()
            .is_some_and(|c| c.target.is_some_and(|t| t.npc_id() == id))
        {
            s.real_magic.interrupt();
            s.dark_knight.clear_sealed_cast();
        }
    }
}

/// Bridge only shared ATK/accuracy/level context; retain the actual ranged
/// weapon, attributes, distance policy and ranged resolver.
pub(super) fn master_ranged_pair(
    s: &mut State,
    target: Target,
    mut attacker: crate::ranged_combat::Fighter,
    defender: crate::physical::Fighter,
) -> Result<(crate::ranged_combat::Fighter, crate::physical::Fighter), String> {
    let context = crate::physical::Fighter {
        level: attacker.level,
        attack: attacker.attack,
        accuracy: attacker.accuracy,
        ..crate::physical::player(s)
    };
    let (changed, defender) = puppetmaster_feedback_actions::modify_pair(
        s,
        Target::Friendly(Recipient::Player),
        target,
        crate::puppetmaster_effects::AttackKind::Ranged,
        context,
        defender,
    )?;
    attacker.attack = changed.attack;
    attacker.accuracy = changed.accuracy;
    Ok((attacker, defender))
}
/// New direct-damage/MP-drain consumers are opt-in; earlier control-spell
/// behavior and periodic pulses remain exact without PFD.
pub(super) fn spell_power(s: &State, target: Target, spell: Spell, raw: u16) -> u16 {
    if !s.puppetmaster_feedback.adopted() {
        return raw;
    }
    burst(s, target, spell).map_or(raw, |(_, percent)| crate::skillchains::scale(raw, percent))
}

// Runtime adapters keep target payload access composite while actor receipts,
// clocks and random streams remain in their original fields. Copies of the small
// public cells avoid exposing an unchecked mutable row across a transaction.
macro_rules! composite_queries {
    ($ty:ty) => {
        impl $ty {
            pub(super) fn pfd_key(&self, target: Target) -> Option<Key> {
                self.puppetmaster_feedback
                    .expanded(&self.mixed.feedback)
                    .key(target)
            }
            pub(super) fn pfd_cell(&self, key: Key) -> Option<crate::puppetmaster_feedback::Cell> {
                self.puppetmaster_feedback
                    .expanded(&self.mixed.feedback)
                    .find(key)
                    .copied()
            }
            pub(super) fn pfd_cells(&self) -> Vec<crate::puppetmaster_feedback::Cell> {
                self.puppetmaster_feedback
                    .expanded(&self.mixed.feedback)
                    .cells()
                    .copied()
                    .collect()
            }
            pub(super) fn pct_cells(&self) -> Vec<crate::puppetmaster_circuits::Cell> {
                self.puppetmaster_circuits
                    .expanded(&self.mixed.circuits)
                    .cells()
                    .copied()
                    .collect()
            }
            pub(super) fn ptk_cells(&self) -> Vec<crate::puppetmaster_toolkit::Cell> {
                self.puppetmaster_toolkit
                    .expanded(&self.mixed.toolkit)
                    .cells()
                    .copied()
                    .collect()
            }
            pub(super) fn validate_pup_composites(&self) -> Result<(), String> {
                let pfd = self.puppetmaster_feedback.expanded(&self.mixed.feedback);
                pfd.validate()?;
                self.puppetmaster_circuits
                    .expanded(&self.mixed.circuits)
                    .validate(&pfd)?;
                self.puppetmaster_toolkit
                    .expanded(&self.mixed.toolkit)
                    .validate(&pfd)
            }
        }
    };
}
composite_queries!(State);
composite_queries!(Checkpoint);
impl State {
    pub(super) fn pfd_allocate(&mut self, target: Target) -> Result<Key, String> {
        self.puppetmaster_feedback
            .expanded_mut(&mut self.mixed.feedback)
            .allocate(target)
    }
    pub(super) fn pfd_update<T>(
        &mut self,
        key: Key,
        change: impl FnOnce(&mut crate::puppetmaster_feedback::Cell) -> Result<T, String>,
    ) -> Result<T, String> {
        self.puppetmaster_feedback
            .expanded_mut(&mut self.mixed.feedback)
            .update_cell(key, change)
    }
    pub(super) fn pct_update<T>(
        &mut self,
        key: Key,
        change: impl FnOnce(&mut crate::puppetmaster_circuits::Cell) -> Result<T, String>,
    ) -> Result<T, String> {
        let pfd = self.puppetmaster_feedback.expanded(&self.mixed.feedback);
        self.puppetmaster_circuits
            .expanded_mut(&mut self.mixed.circuits)
            .update_cell(&pfd, key, change)
    }
    pub(super) fn pct_ensure(&mut self, key: Key) -> Result<(), String> {
        let pfd = self.puppetmaster_feedback.expanded(&self.mixed.feedback);
        self.puppetmaster_circuits
            .expanded_mut(&mut self.mixed.circuits)
            .ensure_cell(&pfd, key)
    }
    pub(super) fn pct_remove(&mut self, key: Key) -> Result<bool, String> {
        let pfd = self.puppetmaster_feedback.expanded(&self.mixed.feedback);
        self.puppetmaster_circuits
            .expanded_mut(&mut self.mixed.circuits)
            .remove(&pfd, key)
    }
    pub(super) fn ptk_remove(&mut self, key: Key) -> Result<bool, String> {
        let pfd = self.puppetmaster_feedback.expanded(&self.mixed.feedback);
        self.puppetmaster_toolkit
            .expanded_mut(&mut self.mixed.toolkit)
            .remove(&pfd, key)
    }
    pub(super) fn ptk_set_effect(
        &mut self,
        key: Key,
        kind: crate::puppetmaster_toolkit::EffectKind,
        power: u16,
        duration: u16,
    ) -> Result<bool, String> {
        let pfd = self.puppetmaster_feedback.expanded(&self.mixed.feedback);
        self.puppetmaster_toolkit
            .expanded_mut(&mut self.mixed.toolkit)
            .set_effect(&pfd, key, kind, power, duration)
    }
    pub(super) fn ptk_set_periodic(
        &mut self,
        key: Key,
        spell: Spell,
        duration: u16,
    ) -> Result<bool, String> {
        let pfd = self.puppetmaster_feedback.expanded(&self.mixed.feedback);
        self.puppetmaster_toolkit
            .expanded_mut(&mut self.mixed.toolkit)
            .set_periodic(&pfd, key, spell, duration)
    }
    pub(super) fn pup_arrive(&mut self) -> Result<(), String> {
        crate::puppetmaster_feedback::expanded::arrive(
            &mut self.puppetmaster_feedback,
            &mut self.mixed.feedback,
            &mut self.puppetmaster_circuits,
            &mut self.mixed.circuits,
            &mut self.puppetmaster_toolkit,
            &mut self.mixed.toolkit,
        )
    }
    pub(super) fn pup_retire_key(&mut self, key: Key) -> Result<bool, String> {
        crate::puppetmaster_feedback::expanded::retire_target(
            key,
            &mut self.puppetmaster_feedback,
            &mut self.mixed.feedback,
            &mut self.puppetmaster_circuits,
            &mut self.mixed.circuits,
            &mut self.puppetmaster_toolkit,
            &mut self.mixed.toolkit,
        )
    }
}
