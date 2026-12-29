//! The level 76-99 abilities of existing families (`crate::post75_abilities`):
//! the shared gate, each ability's effect through its family's path, the
//! record's tick and the "next action" effects the spell paths spend.
use super::*;
use crate::pets::Target;
use crate::post75_abilities::Ability;

impl State {
    /// Why `a` cannot be used now (`None`: it can). The viewer shows the
    /// same gate.
    pub fn post75_ability_blocker(&self, a: Ability) -> Option<&'static str> {
        let level = crate::melee_skills::career_level(self.career);
        let support = crate::job_content::rules_for(self.career)
            .ok()
            .and_then(|r| self.career.support_level_for_selected(r).ok().flatten());
        if let Some(reason) = self
            .post75_abilities
            .blocker(self.career.main(), level, support, a)
        {
            return Some(reason);
        }
        if let Some(reason) = self.special_lifecycle_blocker() {
            return Some(reason);
        }
        if self.item_use.busy()
            || self.projectile.busy()
            || self.party_battle.traits_extra.petrified(0)
        {
            return Some("Finish the current action first");
        }
        match a {
            Ability::SpiritJump | Ability::SoulJump => dragoon_actions::late_jump_blocker(self),
            Ability::EnmityDouse => match dragoon_actions::selected_target(self) {
                Some(t @ Target::Enemy(_))
                    if pet_actions::target_position(self, t).is_some_and(|p| {
                        pet_actions::reaches(self, self.player.position, p, 10.)
                    }) =>
                {
                    None
                }
                _ => Some("Select an enemy within 10m"),
            },
            Ability::Manawell
            | Ability::Spontaneity
            | Ability::NetherVoid
            | Ability::BloodRage
            | Ability::BrazenRush => None,
        }
    }
}

impl Authority {
    /// Use `a`: the gate, then its effect and its recast in the shared
    /// record, all or nothing.
    pub(super) fn use_post75_ability(&mut self, a: Ability) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.post75_ability_blocker(a).is_some() {
            return Ok(false);
        }
        let mut next = self.state.clone();
        let mut amount = None;
        match a {
            Ability::SpiritJump | Ability::SoulJump => {
                amount = Some(dragoon_actions::late_jump(&mut next, a)?);
            }
            Ability::EnmityDouse => {
                // LandSandBoat's `useEnmityDouse`: the target's enmity toward
                // the user falls to the floor (CE 1, VE 0).
                let Some(Target::Enemy(id)) = dragoon_actions::selected_target(&next) else {
                    return Ok(false);
                };
                let scene = next.area.as_ref().map_or(0, |x| x.binding().scene);
                let population = next.area.as_ref().map_or(0, |x| x.identity());
                enmity_ops!(next).set_entry(id, 0, 1, 0, scene, population)?;
            }
            // Effects the next action or the melee rounds read.
            Ability::Manawell
            | Ability::Spontaneity
            | Ability::NetherVoid
            | Ability::BloodRage
            | Ability::BrazenRush => {}
        }
        next.post75_abilities.begin(a);
        next.post75_abilities.validate()?;
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::Post75Ability { ability: a, amount },
        );
        self.state = next;
        Ok(true)
    }
}

/// One 60 Hz tick: the effects end on a knock-out; recasts and effects run
/// down, and an effect that wears off says so.
pub(super) fn tick(s: &mut State) {
    if s.health.hp == 0 {
        s.post75_abilities.clear_effects();
    }
    for a in s.post75_abilities.tick() {
        s.battle
            .push(s.clock.ticks(), crate::battle::Kind::Post75AbilityOff(a));
    }
}

/// After the main spell path accepted and paid a cast (`mana_before` the MP
/// before payment; `quickened` when Chainspell already sped it up): Manawell
/// gives the MP back and is spent (LandSandBoat's NO_SPELL_MP_DEPLETION);
/// Spontaneity makes the cast instant and is spent (its 150 % fast cast,
/// the engine's Chainspell rapid cast). Other spell families do not read
/// them.
pub(super) fn after_paid_cast(
    s: &mut State,
    mana_before: u16,
    quickened: bool,
) -> Result<(), String> {
    if s.post75_abilities.consume(Ability::Manawell) {
        s.magic.mana = s.magic.mana.max(mana_before);
    }
    if !quickened && s.post75_abilities.consume(Ability::Spontaneity) {
        s.real_magic.quicken_paid_cast()?;
    }
    Ok(())
}

/// Drain's or Aspir's `power` with Nether Void (+50 %, LandSandBoat's
/// `absorb_spell.lua`), which the spell spends.
pub(super) fn nether_void(s: &mut State, power: u16) -> u16 {
    if s.post75_abilities.consume(Ability::NetherVoid) {
        let percent = 100 + u32::from(Ability::NetherVoid.definition().power);
        (u32::from(power) * percent / 100).min(u32::from(u16::MAX)) as u16
    } else {
        power
    }
}
