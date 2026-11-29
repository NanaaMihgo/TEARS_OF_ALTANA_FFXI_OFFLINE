//! Explicit, source-bound adoption preserves earned R1 state and paid clocks.
use super::*;

impl State {
    pub fn puppetmaster_mechanics_blocker(&self) -> Option<&'static str> {
        if self.puppetmaster_effects.adopted() {
            return Some("Puppetmaster attachment mechanics already adopted");
        }
        if !self.puppetmaster_rewards.starter_earned() {
            return Some("Earn the starter automaton before adopting attachment mechanics");
        }
        if !crate::campaign::nation_play(self.career.campaign()) {
            return Some("Use your San d'Oria campaign character");
        }
        if self.stars.inside() || self.stars.in_trial() {
            return Some("Leave the solo trial before adopting attachment mechanics");
        }
        if self.pets.player().present() || self.pets.hostile().present() {
            return Some("Dismiss active pets before adopting attachment mechanics");
        }
        if self.battle_group.active() || self.auto_attack.is_some() {
            return Some("Finish the current encounter before adopting attachment mechanics");
        }
        if self.projectile.busy()
            || self.ranged_weapon_skill.pending().is_some()
            || self.ranger.channel().is_some()
            || self.summoner.summon().is_some()
            || self.summoner.payment().is_some()
            || self.puppetmaster.player.pending.is_some()
            || self.puppetmaster.hostile.pending.is_some()
            || self
                .practice
                .is_some_and(|round| round.player_swing.is_some())
        {
            return Some("Finish paid actions before adopting attachment mechanics");
        }
        self.lifecycle_blocker(true)
            .or_else(|| self.player_asleep().then_some("You are asleep"))
            .or_else(|| self.puppetmaster_source_blocker(crate::puppetmaster_gear::STATION))
    }
}

impl Authority {
    pub fn adopt_puppetmaster_mechanics(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.puppetmaster_mechanics_blocker().is_some() {
            return Ok(false);
        }
        let mut next = self.state.clone();
        if !next.puppetmaster_effects.adopt() {
            return Ok(false);
        }
        next.puppetmaster_effects.validate()?;
        self.state = next;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        area::{Actor, Binding, Definition, Role},
        puppetmaster::{Ability, Merits},
        puppetmaster_gear as gear,
        puppetmaster_rewards::Component,
    };
    use std::sync::Arc;

    fn source(h: &mut Authority, ordinal: u16, id: u32, name: &str, role: Role) {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|row| row.area == ordinal)
            .unwrap()
            .scene;
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: ordinal,
                    entity_slot: 21,
                    entity_source: 31,
                    area_source: 41,
                },
                vec![Actor {
                    id,
                    source_row: 1,
                    name: name.into(),
                    home: Vec3::new(0., 0., 2.),
                    radius: 0.3,
                    height: 1.8,
                    role,
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        h.state.collision = Arc::new(CollisionWorld::new([
            [[-160., 0., -160.], [160., 0., 160.], [160., 0., -160.]],
            [[-160., 0., -160.], [-160., 0., 160.], [160., 0., 160.]],
        ]));
        h.state.player.position = Vec3::ZERO;
        h.state.practice = None;
        h.state.battle_group = Default::default();
        h.state.selected_target = None;
        h.state.auto_attack = None;
        h.state.area_combat = crate::area_combat::Population::new(&area);
        h.state.area_motion =
            crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
        h.state.area = Some(area);
    }
    fn station(h: &mut Authority) {
        source(h, 230, gear::STATION, "Endracion", Role::Interactable);
    }
    fn legacy_starter() -> Authority {
        let mut h = super::super::puppetmaster_actions::fixture(50);
        station(&mut h);
        assert!(!h.state.puppetmaster_effects.adopted());
        h
    }
    fn refused(h: &mut Authority) {
        let checkpoint = h.checkpoint();
        assert!(h.state.puppetmaster_mechanics_blocker().is_some());
        assert!(!h.adopt_puppetmaster_mechanics().unwrap());
        assert_eq!(h.checkpoint(), checkpoint);
    }
    fn fund(h: &mut Authority, amount: u32) {
        let mut bytes = h.state.wallet.prepare().encode();
        bytes[16..20].copy_from_slice(&amount.to_le_bytes());
        h.state.wallet = crate::currency::Wallet::decode(&bytes).unwrap();
    }

    #[test]
    fn puppetmaster_effects_adoption_changes_only_the_opt_in_field_and_repeats_do_nothing() {
        let mut h = legacy_starter();
        h.state.health.hp = 7;
        h.state.magic.mana = 3;
        h.state.tactical.weapon_skill_return(123);
        assert!(h
            .state
            .puppetmaster
            .pay(Ability::Activate, Merits::default()));
        assert!(h.state.puppetmaster.award_skill(0, 50));
        fund(&mut h, 4123);
        h.state.clock.tick();
        let mut expected = h.checkpoint();
        assert!(expected.puppetmaster_effects.adopt());
        assert_eq!(h.state.puppetmaster_mechanics_blocker(), None);
        assert!(h.adopt_puppetmaster_mechanics().unwrap());
        assert_eq!(h.checkpoint(), expected);
        refused(&mut h);
    }

    #[test]
    fn puppetmaster_effects_adoption_requires_actual_endracion_area_role_name_range_and_sight() {
        for (ordinal, id, name, role) in [
            (230, gear::SUPPLIER, "Valeriano", Role::Interactable),
            (230, gear::STATION, "Endracion", Role::Hostile),
            (230, gear::STATION, "Impostor", Role::Interactable),
            (231, gear::STATION, "Endracion", Role::Interactable),
        ] {
            let mut h = legacy_starter();
            source(&mut h, ordinal, id, name, role);
            refused(&mut h);
        }
        let mut h = legacy_starter();
        h.state.area = None;
        refused(&mut h);
        station(&mut h);
        h.state.player.position = Vec3::new(10., 0., 0.);
        refused(&mut h);
        station(&mut h);
        h.state.collision = Arc::new(CollisionWorld::new([
            [[-5., 0., 1.], [5., 0., 1.], [5., 5., 1.]],
            [[-5., 0., 1.], [5., 5., 1.], [-5., 5., 1.]],
        ]));
        refused(&mut h);
    }

    #[test]
    fn puppetmaster_effects_adoption_refuses_unowned_downed_combat_cast_and_live_pet() {
        let mut h = legacy_starter();
        h.state.puppetmaster_rewards = Default::default();
        refused(&mut h);
        let mut h = legacy_starter();
        h.state.health.hp = 0;
        refused(&mut h);
        let mut h = legacy_starter();
        h.state.auto_attack = Some(crate::practice::Opponent::Area(gear::STATION));
        refused(&mut h);
        let mut h = legacy_starter();
        h.state.practice = Some(crate::practice::Round::for_opponent(
            crate::practice::Opponent::Area(gear::STATION),
            h.state.health.hp,
        ));
        refused(&mut h);
        let mut h = legacy_starter();
        h.state.magic.casting = Some(30);
        refused(&mut h);
        let mut h = legacy_starter();
        let (_, population) = pet_actions::scene(&h.state);
        h.state.puppetmaster.player.pending = Some(crate::puppetmaster::Receipt {
            action: crate::puppetmaster::Action::Fire,
            target: crate::pets::Target::Enemy(gear::STATION),
            generation: 1,
            scene: crate::campaign::SOUTHERN_SAN_DORIA,
            population,
            assembly: h.state.puppetmaster.assembly(),
            mp: 9,
            tp: 0,
        });
        refused(&mut h);
        let mut h = legacy_starter();
        assert!(h.use_puppetmaster_ability(Ability::Activate).unwrap());
        refused(&mut h);
        let player_pet = h.state.pets.player();
        *h.state.pets.player_mut() = Default::default();
        *h.state.pets.hostile_mut() = player_pet;
        refused(&mut h);
        let mut h = legacy_starter();
        h.movement = Vec2::X;
        let before = h.checkpoint();
        assert!(!h.adopt_puppetmaster_mechanics().unwrap());
        assert_eq!(h.checkpoint(), before);
    }

    #[test]
    fn puppetmaster_effects_paid_starter_adopts_after_success_and_failed_attempts_publish_nothing()
    {
        let mut h = super::super::summoner_tests::at_level(30);
        station(&mut h);
        fund(&mut h, Component::Starter.price() - 1);
        let before = h.checkpoint();
        assert!(!h
            .acquire_puppetmaster_component(Component::Starter)
            .unwrap());
        assert_eq!(h.checkpoint(), before);
        assert!(!h.state.puppetmaster_effects.adopted());
        fund(&mut h, 10000);
        h.state.player.position = Vec3::new(10., 0., 0.);
        let before = h.checkpoint();
        assert!(!h
            .acquire_puppetmaster_component(Component::Starter)
            .unwrap());
        assert_eq!(h.checkpoint(), before);
        h.state.player.position = Vec3::ZERO;
        let mut full = h.state.inventory;
        for supply in gear::supplies() {
            if supply.item as u32 != 17859 && full.used() < full.capacity() {
                full.add(supply.item, 1);
            }
        }
        assert_eq!(full.used(), full.capacity());
        let original = std::mem::replace(&mut h.state.inventory, full);
        let before = h.checkpoint();
        assert!(!h
            .acquire_puppetmaster_component(Component::Starter)
            .unwrap());
        assert_eq!(h.checkpoint(), before);
        h.state.inventory = original;
        let old_runtime = h.state.puppetmaster;
        let old_career = h.state.career;
        let old_clock = h.state.clock;
        assert!(h
            .acquire_puppetmaster_component(Component::Starter)
            .unwrap());
        assert!(h.state.puppetmaster_effects.adopted());
        assert!(h.state.puppetmaster_rewards.starter_earned());
        assert_eq!(h.state.wallet.gil(), 10000 - Component::Starter.price());
        assert_eq!(
            h.state
                .inventory
                .count(crate::inventory::Item::decode(17859).unwrap()),
            1
        );
        assert_eq!(h.state.puppetmaster, old_runtime);
        assert_eq!(h.state.career, old_career);
        assert_eq!(h.state.clock, old_clock);
        let paid = h.checkpoint();
        assert!(!h
            .acquire_puppetmaster_component(Component::Starter)
            .unwrap());
        assert_eq!(h.checkpoint(), paid);
    }

    #[test]
    fn puppetmaster_effects_other_paid_components_do_not_implicitly_adopt_a_legacy_starter() {
        let mut h = legacy_starter();
        source(&mut h, 230, gear::SUPPLIER, "Valeriano", Role::Interactable);
        fund(&mut h, 10000);
        assert!(h
            .acquire_puppetmaster_component(Component::ValoredgeKit)
            .unwrap());
        assert!(h.state.puppetmaster_rewards.owns(Component::ValoredgeKit));
        assert!(!h.state.puppetmaster_effects.adopted());
    }
}
