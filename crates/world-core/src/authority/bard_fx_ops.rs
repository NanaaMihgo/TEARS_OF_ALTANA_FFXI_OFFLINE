//! Complete Bard effect mutation over the legacy BFX record and its overflow
//! lane. The unused policy calls the exact legacy methods (eleven native keys,
//! whose refusal is the accepted predecessor behavior). Under the used policy
//! native keys beyond the legacy slots live in `mixed.bard`.
use crate::bard_effects::{expanded::Overflow, BuffTarget, Field, Pulse};
use crate::bard_music::{Key, Origin, Quote};
use crate::pets::{Recipient, Target};

pub(super) struct BardFx<'a> {
    used: bool,
    overflow: &'a mut Overflow,
    legacy: &'a mut Field,
}

/// Borrows only the two Bard effect fields, so callers keep disjoint borrows.
macro_rules! bard_fx {
    ($state:expr) => {
        $crate::authority::bard_fx_ops::BardFx::new(
            $state.mixed.owners.used(),
            &mut $state.mixed.bard,
            &mut $state.bard_effects,
        )
    };
}
pub(super) use bard_fx;

impl<'a> BardFx<'a> {
    pub(super) fn new(used: bool, overflow: &'a mut Overflow, legacy: &'a mut Field) -> Self {
        Self {
            used,
            overflow,
            legacy,
        }
    }
    pub(super) fn ensure_key(&mut self, target: Target, world: (u64, u64)) -> Result<Key, String> {
        if !self.used {
            return self.legacy.ensure_key(target, world);
        }
        self.legacy
            .expanded_mut(self.overflow)
            .ensure_key(target, world)
    }
    pub(super) fn apply_beneficial(
        &mut self,
        target: BuffTarget,
        origin: Origin,
        quote: Quote,
    ) -> Result<bool, String> {
        if !self.used {
            return self.legacy.apply_beneficial(target, origin, quote);
        }
        self.legacy
            .expanded_mut(self.overflow)
            .apply_beneficial(target, origin, quote)
    }
    pub(super) fn apply_hostile(
        &mut self,
        key: Key,
        origin: Origin,
        quote: Quote,
        divisor: u8,
    ) -> Result<bool, String> {
        if !self.used {
            return self.legacy.apply_hostile(key, origin, quote, divisor);
        }
        self.legacy
            .expanded_mut(self.overflow)
            .apply_hostile(key, origin, quote, divisor)
    }
    pub(super) fn consume_hostile_release(
        &mut self,
        key: Key,
        origin: Origin,
    ) -> Result<bool, String> {
        if !self.used {
            return self.legacy.consume_hostile_release(key, origin);
        }
        self.legacy
            .expanded_mut(self.overflow)
            .consume_hostile_release(key, origin)
    }
    pub(super) fn tick(&mut self, eligible: [bool; 7]) -> Result<Vec<Pulse>, String> {
        if !self.used {
            return self.legacy.tick(eligible);
        }
        self.legacy.expanded_mut(self.overflow).tick(eligible)
    }
    /// The remaining mutations are infallible in the legacy record. Under the
    /// used policy a structural failure is refused by staged validation.
    pub(super) fn wake(&mut self, key: Key) {
        if !self.used {
            return self.legacy.wake(key);
        }
        let _ = self.legacy.expanded_mut(self.overflow).wake(key);
    }
    pub(super) fn retire(&mut self, key: Key) {
        if !self.used {
            return self.legacy.retire(key);
        }
        let _ = self.legacy.expanded_mut(self.overflow).retire(key);
    }
    pub(super) fn dispel_one(&mut self, target: BuffTarget) -> bool {
        if !self.used {
            return self.legacy.dispel_one(target);
        }
        self.legacy
            .expanded_mut(self.overflow)
            .dispel_one(target)
            .unwrap_or(false)
    }
    pub(super) fn on_friendly_ko(&mut self, recipient: Recipient) {
        if !self.used {
            return self.legacy.on_friendly_ko(recipient);
        }
        let _ = self
            .legacy
            .expanded_mut(self.overflow)
            .on_friendly_ko(recipient);
    }
}
