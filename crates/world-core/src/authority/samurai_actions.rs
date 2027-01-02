//! Samurai host admission, finite resources, and source-bound cleanup.
use super::*;
use crate::samurai::{Ability, UseContext};
impl State {
    pub fn samurai_ally_blocker(&self, member: crate::party::Member) -> Option<&'static str> {
        if !crate::samurai::eligible(
            self.career,
            Ability::Shikikoyo,
            self.samurai_rewards.merits(),
        ) {
            return Some("Earn Shikikoyo on main Samurai75");
        }
        let actor = self.party_battle.actor(member);
        if !self.career.party().is_active(member) || !actor.placed || actor.hp == 0 {
            return Some("Select a living loaded party member");
        }
        if actor.position.distance(self.player.position) > 20.
            || self
                .collision
                .segment_hit(actor.position + Vec3::Y, self.player.position + Vec3::Y)
                .is_some()
        {
            return Some("Approach the ally within 20m and sight");
        }
        None
    }
    pub fn samurai_ability_blocker(&self, a: Ability) -> Option<&'static str> {
        if !crate::samurai::eligible(self.career, a, self.samurai_rewards.merits()) {
            return Some("Samurai level or earned merit required");
        }
        if let Some(reason) = self.special_lifecycle_blocker() {
            return Some(reason);
        }
        let action = if a == Ability::MeikyoShisui {
            crate::friendly_afflictions::Action::Special
        } else {
            crate::friendly_afflictions::Action::Ability
        };
        if self.afflictions.retry(0, action) > 0 {
            return Some("Recovering from paralysis");
        }
        if self.projectile.busy()
            || self.item_use.busy()
            || self.party_battle.traits_extra.petrified(0)
        {
            return Some("Finish the current action first");
        }
        if self.samurai.recast(a) > 0 {
            return Some("Samurai ability cooldown");
        }
        if matches!(
            a,
            Ability::MeikyoShisui | Ability::Meditate | Ability::Shikikoyo
        ) && !self.tactical.enabled()
        {
            return Some("Enable tactical points first");
        }
        if a == Ability::MeikyoShisui && self.shared_special_recast() > 0 {
            return Some("Shared special ability cooldown");
        }
        let two = crate::loadout::two_handed_weapon(self.inventory.weapon);
        if matches!(a, Ability::Hasso | Ability::Seigan) && !two {
            return Some("Equip a two-handed weapon");
        }
        if a == Ability::BladeBash {
            if !self.party_battle.physical.enabled() {
                return Some("Starts by itself once you are out of combat");
            }
            if !two
                || crate::melee_skills::weapon(self.inventory)
                    != crate::melee_skills::Skill::GreatKatana
            {
                return Some("Equip a great katana for Blade Bash");
            }
            let Some(target) = self.attack_target() else {
                return Some("Select a loaded hostile target");
            };
            if let Some(reason) = self.encounter_target_blocker(target) {
                return Some(reason);
            }
            if control_position(self, target).is_none_or(|p| {
                p.distance(self.player.position) > 3.
                    || self
                        .collision
                        .segment_hit(p + Vec3::Y, self.player.position + Vec3::Y)
                        .is_some()
            }) {
                return Some("Approach the enemy within 3m and sight");
            }
        }
        if a == Ability::Shikikoyo {
            let Some(ally) = self.samurai.ally() else {
                return Some("Select a Shikikoyo party target");
            };
            if let Some(reason) = self.samurai_ally_blocker(ally) {
                return Some(reason);
            }
            if self.tactical.amount() <= 1000 {
                return Some("Keep more than 1000 TP to share");
            }
            if self.party_battle.actor(ally).tp >= 3000 {
                return Some("The selected ally has full TP");
            }
        }
        None
    }
}
impl Authority {
    pub(super) fn use_samurai_ability(&mut self, a: Ability) -> Result<bool, String> {
        if self.state.samurai_ability_blocker(a).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut next = self.state.clone();
        let ally = next.samurai.ally();
        let ctx = UseContext {
            ready: true,
            two_handed: crate::loadout::two_handed_weapon(next.inventory.weapon),
            great_katana: crate::melee_skills::weapon(next.inventory)
                == crate::melee_skills::Skill::GreatKatana,
            tp: next.tactical.amount(),
            enemy: next.attack_target(),
            ally_space: ally.map_or(0, |m| 3000 - next.party_battle.actor(m).tp),
            scene: next.area.as_ref().map_or(0, |a| a.binding().scene),
            shared_special_recast: next.shared_special_recast(),
        };
        let Some(effect) = next
            .samurai
            .begin(next.career, a, ctx, next.samurai_rewards.merits())
        else {
            return Ok(false);
        };
        let action = if a == Ability::MeikyoShisui {
            crate::friendly_afflictions::Action::Special
        } else {
            crate::friendly_afflictions::Action::Ability
        };
        if paralyzed_attempt(&mut next, 0, action) {
            next.samurai.cancel_effect(a);
            self.state = next;
            return Ok(true);
        }
        if a == Ability::Meditate {
            // A pulse each three seconds.
            let pulses = next.gear(crate::gear_mods::Mod::MeditateSeconds) / 3;
            next.samurai.lengthen_meditate(pulses.clamp(0, 1) as u8);
        }
        next.tactical.weapon_skill_return(effect.tp_grant);
        let mut transferred = 0;
        if effect.transfer > 0 {
            let ally = ally.ok_or("Validated Shikikoyo target disappeared")?;
            transferred = next.party_battle.grant_tp(ally, effect.transfer);
            if transferred == 0 || transferred > next.tactical.amount().saturating_sub(1000) {
                return Err("Validated Shikikoyo transfer disagrees with real TP".into());
            }
            let remaining = next.tactical.amount() - transferred;
            next.tactical.clear();
            next.tactical.weapon_skill_return(remaining);
        }
        if let Some(target) = effect.bash {
            start_encounter_state(&mut next, crate::practice::Opponent::Area(target))?;
            let mut round = next
                .round_for_actor(target)
                .ok_or("Blade Bash lacks its loaded round")?;
            let duel = crate::physical::duel(&next, round, None)
                .ok_or("Blade Bash requires physical melee rules")?;
            let chance = crate::melee_skills::hit_rate(
                duel.friendly.accuracy,
                duel.enemy.evasion,
                duel.friendly.level,
                duel.enemy.level,
            );
            let raw = if duel.enemy.immune
                || round.barrier() == crate::shadow_battle::Barrier::Physical
                || !next.tactical.skills.roll(chance)
            {
                0
            } else {
                duel.resolve_defended(true, &mut next.tactical.skills)
                    .damage
            };
            let amount = round.support_damage(raw);
            store_control_round(&mut next, round)?;
            hurt_control_target(&mut next, target, amount > 0);
            enmity_damage(&mut next, target, 0, amount);
            if amount > 0 && round.active() {
                let plague = next
                    .tactical
                    .skills
                    .roll(next.samurai_rewards.merits().blade_bash * 20);
                next.samurai.apply_bash(ctx.scene, target, plague);
            }
            next.battle.push(
                next.clock.ticks(),
                crate::battle::Kind::SamuraiBash {
                    opponent: round.opponent,
                    amount,
                    plague: next.samurai.plagued(target),
                },
            );
            if round.outcome == crate::practice::Outcome::Won {
                if next.practice.is_some_and(|r| r.opponent == round.opponent) {
                    award_victory(&mut next)?;
                } else {
                    award_control_secondary(&mut next, round)?;
                }
            }
        } else {
            for target in party_action_enemies(&next) {
                enmity_action(&mut next, target, 0);
            }
        }
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::SamuraiAbility {
                ability: a,
                tp: if a == Ability::Shikikoyo {
                    transferred
                } else {
                    effect.tp_grant
                },
                ally,
            },
        );
        self.state = next;
        Ok(true)
    }
}
pub(super) fn tick_samurai(state: &mut State) {
    let plague_pulse = state.samurai.plague_pulse();
    let plague_source = state.samurai.bound_target();
    let mut grant = state.samurai.tick(state.career, state.health.hp > 0);
    if grant > 0 {
        grant += 5 * state.job_rank("meditate_effect");
    }
    state.tactical.weapon_skill_return(grant);
    if plague_pulse {
        if let Some((scene, target)) = plague_source {
            if state
                .area
                .as_ref()
                .is_some_and(|a| a.binding().scene == scene)
                && state
                    .round_for_actor(target)
                    .is_some_and(|r| r.active() && r.enemy_hp > 0)
            {
                let mp = if state.maat_opponent(target) {
                    state.maat.drain_mp(5)
                } else {
                    state.battle_magic.drain_mp(target, 5)
                };
                let tp = if state.maat_opponent(target)
                    && state.maat.job() == Some(crate::jobs::Job::Samurai)
                {
                    state.maat.drain_samurai_tp(100)
                } else {
                    state.samurai.drain_enemy_tp(100)
                };
                state.battle.push(
                    state.clock.ticks(),
                    crate::battle::Kind::SamuraiPlague { target, mp, tp },
                );
            }
        }
    }
    settle_samurai_context(state);
}
pub(super) fn settle_samurai_context(state: &mut State) {
    state.samurai.reconcile(
        state.career,
        state.health.hp > 0,
        state.samurai_rewards.merits(),
    );
    if let Some(ally) = state.samurai.ally() {
        let a = state.party_battle.actor(ally);
        if !state.career.party().is_active(ally) || !a.placed || a.hp == 0 {
            state.samurai.select_ally(None);
        }
    }
    if let Some((scene, target)) = state.samurai.bound_target() {
        if state.area.as_ref().is_none_or(|a| {
            a.binding().scene != scene
                || a.actor(target)
                    .is_none_or(|a| a.role != crate::area::Role::Hostile)
        }) || state
            .round_for_actor(target)
            .is_none_or(|r| !r.active() || r.enemy_hp == 0)
        {
            state.samurai.clear_target();
        }
    }
    if !state.projectile.aiming() {
        state.samurai.clear_payment();
    }
}
