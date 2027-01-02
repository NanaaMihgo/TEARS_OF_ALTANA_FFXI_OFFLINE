//! Ranger commands share the paid projectile transaction; abilities carry intent
//! only. Source ammunition, loaded targets and the saved random stream are host-owned.
use super::*;
use crate::ranger::{Ability, UseContext};

impl State {
    pub fn ranger_scan_targets(&self) -> Vec<(u32, u16)> {
        let radius = crate::ranger::wide_scan_radius(self.career);
        if radius == 0 || self.health.hp == 0 {
            return Vec::new();
        }
        let mut targets: Vec<_> = self
            .npcs
            .iter()
            .filter_map(|npc| {
                if !self.area.as_ref().is_some_and(|area| {
                    area.actor(npc.id)
                        .is_some_and(|actor| actor.role == crate::area::Role::Hostile)
                }) || !self.npc_visible(npc.id)
                    || !self.area_combat.available(npc.id)
                    || self
                        .round_for_actor(npc.id)
                        .is_some_and(|round| round.enemy_hp == 0)
                {
                    return None;
                }
                let distance = control_position(self, npc.id)?.distance(self.player.position);
                (distance <= f32::from(radius)).then_some((npc.id, distance.ceil() as u16))
            })
            .collect();
        targets.sort_unstable_by_key(|(id, distance)| (*distance, *id));
        targets
    }
    pub fn ranger_ability_blocker(&self, ability: Ability) -> Option<&'static str> {
        if !crate::ranger::eligible(self.career, ability, self.ranger_rewards.merits()) {
            return Some("Ranger level or earned merit required");
        }
        if ability == Ability::VelocityShot && self.career.main() != Some(crate::jobs::Job::Ranger)
        {
            return Some("Ranger main job required");
        }
        if let Some(reason) = self.special_lifecycle_blocker() {
            return Some(reason);
        }
        if self.projectile.busy()
            || self.item_use.busy()
            || self.party_battle.traits_extra.petrified(0)
        {
            return Some("Finish the current action first");
        }
        if self.ranger.recast(ability) > 0 {
            return Some("Ranger ability cooldown");
        }
        if self
            .afflictions
            .retry(0, crate::friendly_afflictions::Action::Ability)
            > 0
        {
            return Some("Recovering from paralysis");
        }
        if ability == Ability::EagleEyeShot {
            if self.shared_special_recast() > 0 {
                return Some("Shared special ability cooldown");
            }
            if let Some(reason) = self.fire_ranged_blocker() {
                return Some(reason);
            }
            let shot = crate::ranged_gear::shot(
                self.inventory.loadout.get(crate::loadout::Slot::Range),
                self.inventory.loadout.get(crate::loadout::Slot::Ammo),
                self.career,
            )
            .ok()?;
            if !crate::ranger::launcher(shot) {
                return Some("Eagle Eye Shot needs a launcher and ammunition");
            }
        }
        if ability == Ability::Shadowbind {
            let Some(target) = self.attack_target() else {
                return Some("Select a hostile target");
            };
            if let Some(reason) = self.encounter_target_blocker(target) {
                return Some(reason);
            }
            let Some(position) = control_position(self, target) else {
                return Some("Select a loaded hostile target");
            };
            if position.distance(self.player.position) > 25.
                || self
                    .collision
                    .segment_hit(position + Vec3::Y, self.player.position + Vec3::Y)
                    .is_some()
            {
                return Some("Approach the enemy within 25m and sight");
            }
        }
        if ability == Ability::Scavenge {
            if let Some((item, count)) = self.ranger.scavenge_loot() {
                let mut bag = self.inventory;
                if !bag.add(item, count) {
                    return Some("Make room for recovered ammunition");
                }
            }
        }
        None
    }
}
impl Authority {
    pub(super) fn use_ranger_ability(&mut self, ability: Ability) -> Result<bool, String> {
        if ability == Ability::EagleEyeShot {
            return self.begin_ranger_projectile(None, true);
        }
        if self.state.ranger_ability_blocker(ability).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut staged = self.state.clone();
        let context = UseContext {
            ready: true,
            enemy: staged.attack_target(),
            scavenge_space: true,
            shared_special_recast: staged.shared_special_recast(),
            ..Default::default()
        };
        let Some(outcome) = staged.ranger.begin(
            staged.career,
            ability,
            context,
            staged.ranger_rewards.merits(),
        ) else {
            return Ok(false);
        };
        if paralyzed_attempt(&mut staged, 0, crate::friendly_afflictions::Action::Ability) {
            staged.ranger.cancel_effect(ability);
            self.state = staged;
            return Ok(true);
        }
        if let Some((item, count)) = outcome.ammunition {
            // Scavenge Effect: a chance of one more for each piece found.
            let chance = staged.merit("scavenge_effect").min(100) as u8;
            let mut more = 0;
            for _ in 0..count {
                more += u16::from(chance > 0 && staged.tactical.skills.roll(chance));
            }
            let whole = staged.inventory.add(item, count + more);
            if !whole && !staged.inventory.add(item, count) {
                return Err("Validated Scavenge recovery no longer fits".into());
            }
            staged.ranger.commit_scavenge();
        }
        if let Some(target) = outcome.target {
            start_encounter_state(&mut staged, crate::practice::Opponent::Area(target))?;
            enmity_action(&mut staged, target, 0);
        } else if ability != Ability::Camouflage {
            for target in party_action_enemies(&staged) {
                enmity_action(&mut staged, target, 0);
            }
        }
        staged.battle.push(
            staged.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(match ability {
                Ability::Sharpshot => {
                    "Sharpshot improves ranged accuracy, including distant shots."
                }
                Ability::Scavenge if outcome.ammunition.is_some() => {
                    "Scavenge recovers ammunition from actual spent shots."
                }
                Ability::Scavenge => "Scavenge finds no recoverable ammunition.",
                Ability::Camouflage => {
                    "Camouflage conceals you from sight and reduces ranged enmity."
                }
                Ability::Barrage => "Barrage prepares a paid volley; each arrow can miss.",
                Ability::Shadowbind => {
                    "Shadowbind restricts the original enemy's movement until damage or expiry."
                }
                Ability::UnlimitedShot => {
                    "Unlimited Shot preserves ammunition on your next successful ranged hit."
                }
                Ability::VelocityShot => "Velocity Shot favors ranged power and speed over melee.",
                Ability::FlashyShot => {
                    "Flashy Shot prepares a powerful, conspicuous ranged attack."
                }
                Ability::StealthShot => {
                    "Stealth Shot prepares one ranged attack with reduced enmity."
                }
                Ability::EagleEyeShot => {
                    unreachable!("Eagle Eye Shot uses the shared projectile packet")
                }
            }),
        );
        self.state = staged;
        Ok(true)
    }
}
pub(super) fn settle_ranger_ammo_return(state: &mut State) {
    if let Some(item) = state.ranger.ammo_credit() {
        if restore_ranger_ammo(state, item) {
            state.ranger.clear_ammo_credit();
        }
    }
}

pub(super) fn restore_ranger_ammo(state: &mut State, item: crate::inventory::Item) -> bool {
    if !state.inventory.add(item, 1) {
        return false;
    }
    if state
        .inventory
        .loadout
        .get(crate::loadout::Slot::Ammo)
        .is_none()
        && crate::ranged_gear::shot(
            state.inventory.loadout.get(crate::loadout::Slot::Range),
            Some(item),
            state.career,
        )
        .is_ok()
    {
        state
            .inventory
            .loadout
            .set(crate::loadout::Slot::Ammo, Some(item));
    }
    true
}
pub(super) fn settle_ranger_context(state: &mut State) {
    state.ranger.reconcile(
        state.career,
        state.health.hp > 0,
        state.ranger_rewards.merits(),
    );
    if let Some(target) = state.ranger.bind_target() {
        let live = state
            .round_for_actor(target)
            .is_some_and(|r| r.active() && r.enemy_hp > 0)
            && state.area.as_ref().is_some_and(|area| {
                area.actor(target)
                    .is_some_and(|a| a.role == crate::area::Role::Hostile)
            });
        if !live {
            state.ranger.cancel_effect(Ability::Shadowbind);
        }
    }
    if !state.projectile.aiming() {
        state.ranger.clear_channel();
    }
    settle_ranger_ammo_return(state);
}
