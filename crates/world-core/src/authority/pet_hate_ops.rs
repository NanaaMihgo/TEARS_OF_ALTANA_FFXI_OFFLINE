//! Complete player-PET hate over the legacy pet record and its overflow lane.
//! The unused policy calls the exact legacy pet methods. Under the used policy
//! hate beyond the eleven legacy targets lives in `mixed.pets`.
use super::*;
use crate::pets::{expanded::Overflow, expanded::Side, Field};

pub(super) struct PetHate<'a> {
    used: bool,
    overflow: &'a mut Overflow,
    field: &'a mut Field,
}

/// Borrows only the two PET fields, so callers keep disjoint borrows.
macro_rules! pet_hate {
    ($state:expr) => {
        $crate::authority::pet_hate_ops::PetHate::new(
            $state.mixed.owners.used(),
            &mut $state.mixed.pets,
            &mut $state.pets,
        )
    };
}
pub(super) use pet_hate;

impl<'a> PetHate<'a> {
    pub(super) fn new(used: bool, overflow: &'a mut Overflow, field: &'a mut Field) -> Self {
        Self {
            used,
            overflow,
            field,
        }
    }
    pub(super) fn enmity_claim(&mut self, target: u32, ce: u16, ve: u16) -> Result<(), String> {
        if !self.used {
            return self.field.player_mut().enmity_claim(target, ce, ve);
        }
        self.overflow
            .enmity_claim(self.field, Side::Player, target, ce, ve)
    }
    pub(super) fn enmity_damage(&mut self, target: u32, hp: u16) -> Result<(), String> {
        if !self.used {
            return self.field.player_mut().enmity_damage(target, hp);
        }
        self.overflow
            .enmity_damage(self.field, Side::Player, target, hp)
    }
    pub(super) fn set_enmity(&mut self, target: u32, ce: u16, ve: u16) -> Result<bool, String> {
        if !self.used {
            return self.field.player_mut().set_enmity(target, ce, ve);
        }
        self.overflow
            .set_enmity(self.field, Side::Player, target, ce, ve)
    }
    /// Hurt is a no-op for unknown targets in both lanes; a structural
    /// failure is refused by staged ownership validation.
    pub(super) fn enmity_hurt(&mut self, target: u32, hp: u16) {
        if !self.used {
            return self.field.player_mut().enmity_hurt(target, hp);
        }
        let _ = self
            .overflow
            .enmity_hurt(self.field, Side::Player, target, hp);
    }
    pub(super) fn retain_enemies(&mut self, ids: &[u32]) {
        if !self.used {
            return self.field.player_mut().retain_enemies(ids);
        }
        let _ = self.overflow.retain_enemies(self.field, Side::Player, ids);
    }
}

impl State {
    /// Complete player-PET hate score/entry across both lanes.
    pub(super) fn pet_enmity_score(&self, target: u32) -> u32 {
        self.mixed.pets.checked_view(&self.pets).map_or_else(
            |_| self.pets.player().enmity_score(target),
            |view| view.enmity_score(Side::Player, target),
        )
    }
    pub(super) fn pet_enmity_entry(&self, target: u32) -> Option<(u16, u16)> {
        self.mixed.pets.checked_view(&self.pets).map_or_else(
            |_| self.pets.player().enmity_entry(target),
            |view| view.enmity_entry(Side::Player, target),
        )
    }
}
