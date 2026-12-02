//! Complete enmity over the legacy ENV store and its overflow lane. Every
//! mechanic still runs in the frozen legacy row engine; overflow allocates only
//! when the eleven legacy rows are full, so the unused policy stays byte-exact.
use super::*;
use crate::enmity::{expanded::Overflow, Field};

pub(super) struct EnmityOps<'a> {
    overflow: &'a mut Overflow,
    legacy: &'a mut Field,
}

/// Borrows only the two enmity fields, so callers may hold disjoint borrows.
macro_rules! enmity_ops {
    ($state:expr) => {
        $crate::authority::enmity_ops::EnmityOps::new(&mut $state.mixed.enmity, &mut $state.enmity)
    };
}
pub(super) use enmity_ops;

impl<'a> EnmityOps<'a> {
    pub(super) fn new(overflow: &'a mut Overflow, legacy: &'a mut Field) -> Self {
        Self { overflow, legacy }
    }
}

impl State {
    /// Complete read view; `None` only for structurally invalid state, which
    /// the staged ownership validation refuses before publication.
    pub(super) fn enmity_view(&self) -> Option<crate::enmity::expanded::View<'_>> {
        self.mixed.enmity.checked_view(&self.enmity).ok()
    }
}

impl EnmityOps<'_> {
    pub(super) fn claim(
        &mut self,
        target: u32,
        actor: u8,
        ce: u16,
        ve: u16,
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        self.overflow
            .claim(self.legacy, target, actor, ce, ve, scene, population)
    }
    pub(super) fn damage(
        &mut self,
        target: u32,
        actor: u8,
        hp: u16,
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        self.overflow
            .damage(self.legacy, target, actor, hp, scene, population)
    }
    /// Set `actor`'s enmity on `target` to exactly (`ce`, `ve`) through the
    /// overflow-aware store (Enmity Douse, `crate::post75_abilities`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn set_entry(
        &mut self,
        target: u32,
        actor: u8,
        ce: u16,
        ve: u16,
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        self.overflow
            .set_entry(self.legacy, target, actor, ce, ve, scene, population)
    }
    pub(super) fn provoke(
        &mut self,
        target: u32,
        actor: u8,
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        self.overflow
            .provoke(self.legacy, target, actor, scene, population)
    }
    pub(super) fn heal(
        &mut self,
        actor: u8,
        hp: u16,
        eligible: &[u32],
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        self.overflow
            .heal(self.legacy, actor, hp, eligible, scene, population)
    }
    pub(super) fn hurt(
        &mut self,
        target: u32,
        actor: u8,
        hp: u16,
        max_hp: u16,
    ) -> Result<(), String> {
        self.overflow.hurt(self.legacy, target, actor, hp, max_hp)
    }
    pub(super) fn withdraw(
        &mut self,
        target: u32,
        actor: u8,
        ce: u16,
        ve: u16,
    ) -> Result<(u16, u16), String> {
        self.overflow.withdraw(self.legacy, target, actor, ce, ve)
    }
    pub(super) fn transfer(&mut self, from: u8, percent: u8) -> Result<(u32, u32), String> {
        self.overflow.transfer(self.legacy, from, percent)
    }
    pub(super) fn tick(&mut self) -> Result<(), String> {
        self.overflow.tick(self.legacy)
    }
    pub(super) fn retain_targets(&mut self, targets: &[u32]) -> Result<(), String> {
        self.overflow.retain_targets(self.legacy, targets)
    }
    pub(super) fn retain_actors(&mut self, actors: u8) -> Result<(), String> {
        self.overflow.retain_actors(self.legacy, actors)
    }
}
