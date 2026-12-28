//! Dark Knight actions use trusted career, loaded-target, equipment and HP
//! evidence. Commands carry only the selected ability; payment publishes once.
use super::*;
use crate::dark_knight::{Ability, UseContext};

impl State {
    pub fn dark_knight_ability_blocker(&self, ability: Ability) -> Option<&'static str> {
        if !crate::dark_knight::eligible(self.career, ability, self.dark_knight_rewards.merits()) {
            return Some("Dark Knight job level or earned merit required");
        }
        if let Some(reason) = self.special_lifecycle_blocker() {
            return Some(reason);
        }
        if self.party_battle.traits_extra.petrified(0) {
            return Some("Petrified");
        }
        if self.projectile.busy() || self.item_use.busy() || self.dark_magic.cast().is_some() {
            return Some("Finish the current action first");
        }
        if self
            .afflictions
            .retry(0, crate::friendly_afflictions::Action::Ability)
            > 0
        {
            return Some("Recovering from paralysis");
        }
        if self.dark_knight.recast(ability) > 0 {
            return Some("Dark Knight ability cooldown");
        }
        if ability == Ability::BloodWeapon && self.shared_special_recast() > 0 {
            return Some("Shared special ability cooldown");
        }
        if ability != Ability::WeaponBash {
            return None;
        }
        if !crate::loadout::two_handed(self.inventory.weapon) {
            return Some("Equip a two-handed weapon");
        }
        if self.selected_hostile_pet.is_some() {
            return pet_actions::hostile_bash_blocker(self);
        }
        let Some(target) = self.attack_target() else {
            return Some("Select a hostile target");
        };
        if let Some(reason) = self.encounter_target_blocker(target) {
            return Some(reason);
        }
        let Some(enemy) = self.npcs.iter().find(|npc| npc.id == target) else {
            return Some("Select a loaded hostile target");
        };
        if enemy.position.distance_squared(self.player.position)
            > crate::monster_size::melee_reach(target).powi(2)
            || self
                .collision
                .segment_hit(enemy.position + Vec3::Y, self.player.position + Vec3::Y)
                .is_some()
        {
            Some("Approach the enemy within weapon reach and sight")
        } else {
            None
        }
    }
}

impl Authority {
    pub(super) fn use_dark_knight_ability(&mut self, ability: Ability) -> Result<bool, String> {
        if self.state.dark_knight_ability_blocker(ability).is_some() || self.movement != Vec2::ZERO
        {
            return Ok(false);
        }
        let mut staged = self.state.clone();
        let context = UseContext {
            ready: true,
            hp: staged.health.hp,
            // Eye cannot be active while its recast is zero, so this is the
            // original cap at admission. The resulting cap applies afterward.
            max_hp: staged.resource_caps().hp,
            two_handed: crate::loadout::two_handed(staged.inventory.weapon),
            enemy: if ability == Ability::WeaponBash {
                staged
                    .selected_hostile_pet
                    .map(|(owner, _)| owner)
                    .or_else(|| staged.attack_target())
            } else {
                staged.attack_target()
            },
            shared_special_recast: staged.shared_special_recast(),
        };
        let Some(mut outcome) = staged.dark_knight.begin(
            staged.career,
            ability,
            context,
            staged.dark_knight_rewards.merits(),
        ) else {
            return Ok(false);
        };
        if paralyzed_attempt(&mut staged, 0, crate::friendly_afflictions::Action::Ability) {
            staged.dark_knight.cancel_effect(ability);
            self.state = staged;
            return Ok(true);
        }
        if outcome.hp_cost > 0 {
            staged.health.hp = staged.health.hp.saturating_sub(outcome.hp_cost);
            if let Some(round) = &mut staged.practice {
                round.player_hp = staged.health.hp;
            }
        }
        if ability == Ability::WeaponBash {
            let worn = staged.gear(crate::gear_mods::Mod::WeaponBash).max(0) / 100;
            outcome.damage += worn as u16;
            if staged.selected_hostile_pet.is_some() {
                // The native book supplies its normal paid recast and potency.
                // Its temporary owner placeholder must never become an effect.
                staged.dark_knight.cancel_effect(ability);
                pet_actions::apply_hostile_bash(&mut staged, outcome.damage, outcome.stun_ticks)?;
            } else {
                let target = outcome
                    .target
                    .ok_or("Validated Weapon Bash target missing")?;
                start_encounter_state(&mut staged, crate::practice::Opponent::Area(target))?;
                let physical = staged.opponent_physical(target, outcome.damage);
                let damage = staged
                    .practice
                    .as_mut()
                    .map_or(0, |round| round.apply_extra_damage(physical));
                enmity_action(&mut staged, target, 0);
                enmity_damage(&mut staged, target, 0, damage);
                hurt_control_target(&mut staged, target, damage > 0);
                staged.area_combat.resolve(staged.practice);
                award_victory(&mut staged)?;
            }
        } else {
            for target in party_action_enemies(&staged) {
                enmity_action(&mut staged, target, 0);
            }
        }
        staged.battle.push(
            staged.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(match ability {
                Ability::LastResort => {
                    "Last Resort raises attack and lowers defense for thirty seconds."
                }
                Ability::Souleater => "Souleater trades HP for damage on landed melee hits.",
                Ability::ArcaneCircle => {
                    "Arcane Circle strengthens attacks against bound arcana enemies."
                }
                Ability::WeaponBash => "Weapon Bash strikes and stuns the enemy.",
                Ability::BloodWeapon => "Blood Weapon restores HP from actual landed melee damage.",
                Ability::DarkSeal => "Dark Seal strengthens the next accepted dark magic cast.",
                Ability::DiabolicEye => "Diabolic Eye lowers maximum HP and improves accuracy.",
            }),
        );
        self.state = staged;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(job: crate::jobs::Job) -> Authority {
        let previous = crate::steal::tests::authority_fixture();
        let area = previous.state().area.clone().unwrap();
        let mut authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            area.binding().scene,
            area,
        )
        .unwrap()
        .with_character_storage()
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_royal_content(true)
        .unwrap()
        .with_stars_content(true)
        .unwrap()
        .with_steal_content(true)
        .unwrap()
        .with_special_content(true)
        .unwrap();
        let mut checkpoint = previous.checkpoint();
        {
            let checkpoint = checkpoint.data_mut();
            checkpoint
                .career
                .change_main(
                    job,
                    crate::jobs::ChangeContext {
                        at_job_change_location: true,
                        alive: true,
                        ..Default::default()
                    },
                    crate::job_content::rules_for(checkpoint.career).unwrap(),
                )
                .unwrap();
        }
        {
            let checkpoint = checkpoint.data_mut();
            checkpoint
                .career
                .award(
                    crate::campaign::progression()
                        .unwrap()
                        .threshold(35)
                        .unwrap(),
                    crate::job_content::rules_for(checkpoint.career).unwrap(),
                )
                .unwrap();
        }
        {
            let checkpoint = checkpoint.data_mut();
            checkpoint.health.hp = crate::resources::caps(checkpoint.career).hp;
        }
        {
            let checkpoint = checkpoint.data_mut();
            checkpoint.magic.mana = crate::resources::caps(checkpoint.career).mp;
        }
        {
            let checkpoint = checkpoint.data_mut();
            checkpoint.special.adopt(checkpoint.career, true).unwrap();
        }
        authority.restore(checkpoint.clone()).unwrap();
        authority
    }
    fn send(authority: &mut Authority, ability: Ability) -> bool {
        authority
            .receive(
                &Request {
                    sequence: authority.next_sequence(),
                    command: Command::UseDarkKnightAbility(ability),
                }
                .encode()
                .unwrap(),
            )
            .unwrap()
    }
    #[test]
    fn ordinary_dark_knight_command_pays_once_and_continues_from_checkpoint() {
        let mut authority = fixture(crate::jobs::Job::DarkKnight);
        assert!(send(&mut authority, Ability::LastResort));
        assert_eq!(authority.state.dark_knight.attack(100, 0), 115);
        let paid = authority.checkpoint();
        assert!(!send(&mut authority, Ability::LastResort));
        assert_eq!(authority.checkpoint(), paid);
        let mut restored = fixture(crate::jobs::Job::DarkKnight);
        restored.restore(paid.clone()).unwrap();
        for _ in 0..3 {
            authority.advance(1. / 60.).unwrap();
            restored.advance(1. / 60.).unwrap();
        }
        assert_eq!(authority.checkpoint(), restored.checkpoint());
        assert_eq!(
            authority.state.dark_knight.recast(Ability::LastResort),
            300 * 60 - 3
        );
    }
    #[test]
    fn paused_and_wrong_job_commands_leave_gameplay_unchanged() {
        let mut wrong = fixture(crate::jobs::Job::Warrior);
        let before = wrong.checkpoint();
        assert!(!send(&mut wrong, Ability::LastResort));
        assert_eq!(wrong.checkpoint(), before);
        let mut paused = fixture(crate::jobs::Job::DarkKnight);
        paused.state.paused = true;
        let before = paused.checkpoint();
        assert!(!send(&mut paused, Ability::Souleater));
        assert_eq!(paused.checkpoint(), before);
    }
}
