//! Complete Control mutation over Group controls and their overflow lane.
//! The unused policy calls the exact legacy methods: scripted formations may
//! exceed the eight legacy status rows, where legacy refusal is the accepted
//! behavior and must never allocate overflow or create used history. Under the
//! used policy a structural failure degrades to the legacy-shaped no-op; the
//! staged ownership validation then refuses publication.
use super::*;
use crate::control_magic::{expanded::Overflow, Field};
use crate::spellbook::Spell;

pub(super) struct ControlOps<'a> {
    used: bool,
    overflow: &'a mut Overflow,
    legacy: &'a mut Field,
}

/// Borrows only the two Control fields, so callers keep disjoint borrows.
macro_rules! control_ops {
    ($state:expr) => {
        $crate::authority::control_ops::ControlOps::new(
            $state.mixed.owners.used(),
            &mut $state.mixed.control,
            &mut $state.battle_group.controls,
        )
    };
}
pub(super) use control_ops;

impl<'a> ControlOps<'a> {
    pub(super) fn new(used: bool, overflow: &'a mut Overflow, legacy: &'a mut Field) -> Self {
        Self {
            used,
            overflow,
            legacy,
        }
    }
    pub(super) fn apply(&mut self, id: u32, spell: Spell, divisor: u16) -> bool {
        if !self.used {
            return self.legacy.apply(id, spell, divisor);
        }
        self.overflow
            .apply(self.legacy, id, spell, divisor)
            .unwrap_or(false)
    }
    pub(super) fn apply_duration(&mut self, id: u32, spell: Spell, ticks: u16) -> bool {
        if !self.used {
            return self.legacy.apply_duration(id, spell, ticks);
        }
        self.overflow
            .apply_duration(self.legacy, id, spell, ticks)
            .unwrap_or(false)
    }
    pub(super) fn clear_ailments(&mut self, id: u32) {
        if !self.used {
            return self.legacy.clear_ailments(id);
        }
        let _ = self.overflow.clear_ailments(self.legacy, id);
    }
    pub(super) fn clear_family(&mut self, id: u32, spell: Spell) {
        if !self.used {
            return self.legacy.clear_family(id, spell);
        }
        let _ = self.overflow.clear_family(self.legacy, id, spell);
    }
    pub(super) fn clear_poison(&mut self, id: u32) {
        if !self.used {
            return self.legacy.clear_poison(id);
        }
        let _ = self.overflow.clear_poison(self.legacy, id);
    }
    pub(super) fn hurt(&mut self, id: u32, positive: bool, break_bind: bool) {
        if !self.used {
            return self.legacy.hurt(id, positive, break_bind);
        }
        let _ = self.overflow.hurt(self.legacy, id, positive, break_bind);
    }
    pub(super) fn prepare_pools(&mut self, rounds: &[Option<crate::practice::Round>]) {
        if !self.used {
            return self.legacy.prepare_pools(rounds);
        }
        let _ = self.overflow.prepare_checked(self.legacy, rounds);
    }
    pub(super) fn reconcile(&mut self, rounds: &[Option<crate::practice::Round>]) {
        if !self.used {
            return self.legacy.reconcile(rounds);
        }
        let _ = self.overflow.reconcile(self.legacy, rounds);
    }
    pub(super) fn drain_mp(&mut self, id: u32, amount: u16) -> u16 {
        if !self.used {
            return self.legacy.drain_mp(id, amount);
        }
        self.overflow.drain_mp(self.legacy, id, amount).unwrap_or(0)
    }
    pub(super) fn advance_tick(&mut self) {
        if !self.used {
            return self.legacy.advance_tick();
        }
        let _ = self.overflow.advance_tick(self.legacy);
    }
}
