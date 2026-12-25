//! Normal melee extras keep their captured independent pet recipient. The
//! native-owner round supplies only the existing global melee recovery.
use super::*;
use crate::pets::{Owner, Recipient, Target};

/// Capture these facts at the real base hand's impact, before its deliberately
/// zero owner damage is published. A missed accuracy check differs from a
/// landed zero-damage hit, an absorbed hit, and an out-of-contact attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Trigger {
    pub scene: u64,
    pub population: u64,
    pub contact: bool,
    pub landed: bool,
    pub positive_physical: bool,
}

fn current_pet(
    state: &State,
    recipient: Recipient,
    trigger: Trigger,
) -> Option<crate::pets::State> {
    let pet = state.pets.hostile();
    let Some(Owner::Hostile(owner)) = pet.owner() else {
        return None;
    };
    if !trigger.contact
        || !dragoon_actions::targetable(state, Recipient::Player)
        || !dragoon_actions::targetable(state, recipient)
        || trigger.positive_physical && !trigger.landed
        || state.health.hp == 0
        || !state.tactical.skills.enabled()
        || !state.party_battle.physical.enabled()
        || pet_actions::scene(state) != (trigger.scene, trigger.population)
        || !pet.admits(recipient)
        || !pet.placed()
        || (pet.scene(), pet.population()) != (trigger.scene, trigger.population)
        || !state.practice.is_some_and(|round| {
            round.active()
                && round.enemy_hp > 0
                && round.opponent.npc_id() == owner
                && round.cooldown > 0
        })
        || !pet_actions::reaches(state, state.player.position, pet.position(), 2.5)
    {
        return None;
    }
    Some(pet)
}

fn strike(
    state: &mut State,
    recipient: Recipient,
    trigger: Trigger,
    zanshin: bool,
) -> Result<(), String> {
    let Some(pet) = current_pet(state, recipient, trigger) else {
        return Ok(());
    };
    let source = crate::physical::player(state);
    let target = pet_actions::fighter_with_effects(state, pet)?;
    if target.immune {
        return Ok(());
    }
    let chance =
        crate::melee_skills::hit_rate(source.accuracy, target.evasion, source.level, target.level);
    let requested = if state.tactical.skills.roll(chance) {
        crate::physical::resolve(source, target, &mut state.tactical.skills)
    } else {
        0
    };
    if !zanshin {
        // This endpoint owns actual HP clamping, native damage callbacks,
        // ordinary per-hit TP/StoreTP, skill growth and the typed impact log.
        return pet_defense::settle_player_melee_hits(state, vec![(recipient, requested)]);
    }
    // Match the native Zanshin consumer: normal physical callbacks, ordinary
    // delay TP and its own Ikishoten return, without enspell/proc recursion.
    let actual = pet_defense::player_physical_impact(state, recipient, requested, true)?;
    if actual > 0 {
        state.pets.hostile_mut().grant_tp(100);
    }
    let delay = state.strike_delay();
    samurai_normal_tp(
        (store_tp_bonus(state), &mut state.tactical),
        state.samurai,
        state.career,
        true,
        actual,
        delay,
        0,
    );
    if actual > 0 {
        samurai_ws_tp(
            &mut state.tactical,
            state.samurai,
            state.career,
            crate::samurai::ikishoten(state.career, state.samurai_rewards.merits()),
        );
        let skill = crate::melee_skills::weapon(state.inventory);
        let gain = state
            .tactical
            .skills
            .train(state.career, skill, pet.level());
        if gain > 0 {
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::SkillUp {
                    skill,
                    total: state.tactical.skills.raw(skill),
                    gain,
                },
            );
        }
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::PetHit {
            pet: recipient,
            target: Target::Friendly(Recipient::Player),
            amount: actual,
            outgoing: false,
        },
    );
    pet_actions::settle_lifecycle(state)
}

fn admitted_strike(
    state: &mut State,
    recipient: Recipient,
    trigger: Trigger,
    chance: u8,
    zanshin: bool,
) -> Result<(), String> {
    if chance > 0
        && current_pet(state, recipient, trigger).is_some()
        && state.tactical.skills.roll(chance)
    {
        strike(state, recipient, trigger, zanshin)?;
    }
    Ok(())
}

/// The caller invokes this once for an actual base hand, after settling its
/// independent pet damage. No new swing, recovery clock or native owner target
/// is created. Each extra has its own ordinary physical accuracy/damage check.
pub(super) fn resolve(
    state: &mut State,
    recipient: Recipient,
    trigger: Trigger,
) -> Result<(), String> {
    if current_pet(state, recipient, trigger).is_none() {
        return Ok(());
    }
    if trigger.positive_physical {
        let double = if state.party_battle.traits.enabled() {
            crate::job_traits::chance(state.career, crate::job_traits::Trait::DoubleAttack)
        } else {
            0
        };
        let double = double
            .saturating_add(
                state
                    .summoner_favor_bonus(0, crate::summoner::Summon::Ifrit)
                    .min(100) as u8,
            )
            .saturating_add(state.gear_chance(crate::gear_mods::Mod::DoubleAttack))
            .min(100);
        let triple = if state.party_battle.traits_extra.enabled() {
            crate::job_traits_extra::triple_attack_chance(state.career)
        } else {
            0
        }
        .saturating_add(state.gear_chance(crate::gear_mods::Mod::TripleAttack));
        // Preserve the existing authored native policy: DA and TA are separate
        // rolls, each admitting one additional strike, with no recursive rolls.
        admitted_strike(state, recipient, trigger, double, false)?;
        admitted_strike(state, recipient, trigger, triple, false)?;
        let kick = state.kick_chance();
        if state.weapon_hands() == 2 {
            admitted_strike(state, recipient, trigger, kick, false)?;
        }
    } else if !trigger.landed && crate::loadout::two_handed_weapon(state.inventory.weapon) {
        // Current native Zanshin is missed-normal-twohand-only. Hasso does not
        // turn a landed/absorbed hit into a miss; Seigan retains its separate
        // earned defensive policy. Their normal fighter/delay modifiers remain.
        admitted_strike(
            state,
            recipient,
            trigger,
            crate::gear_mods::chance(
                crate::samurai::zanshin(state.career).saturating_add(
                    state
                        .merits
                        .job_points
                        .gift_bonus(crate::job_points::modifier::ZANSHIN, state.career)
                        .min(100) as u8,
                ),
                state.gear(crate::gear_mods::Mod::Zanshin),
            ),
            true,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        inventory::Item,
        jobs::{ChangeContext, Job},
        pets::Admission,
    };

    fn send(h: &mut Authority, command: Command) -> bool {
        h.request(Request {
            sequence: h.next_sequence(),
            command,
        })
        .unwrap()
    }

    fn hostile(h: &mut Authority) -> (Recipient, Trigger) {
        let round = h.state.practice.unwrap();
        let owner = round.opponent.npc_id();
        let (scene, population) = pet_actions::scene(&h.state);
        let admission = Admission::called(
            Owner::Hostile(owner),
            4,
            crate::melee_skills::foe_level(round),
            scene,
            population,
        )
        .unwrap();
        assert!(h.state.pets.hostile_mut().admit(admission).unwrap());
        let position = h.state.player.position + Vec3::X * 1.2;
        assert!(h
            .state
            .pets
            .hostile_mut()
            .place(scene, population, position, 0.));
        (
            h.state.pets.hostile().recipient().unwrap(),
            Trigger {
                scene,
                population,
                contact: true,
                landed: true,
                positive_physical: true,
            },
        )
    }

    fn recover(h: &mut Authority) {
        let round = h.state.practice.as_mut().unwrap();
        round.cooldown = 79;
        round.player_swing = Some(15);
    }

    fn bst_war() -> Authority {
        let mut h = beastmaster_tests::fixture();
        let context = ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        let rules = crate::job_content::rules_for(h.state.career).unwrap();
        h.state
            .career
            .change_main(Job::Warrior, context, rules)
            .unwrap();
        let xp = crate::campaign::progression()
            .unwrap()
            .threshold(37)
            .unwrap()
            .saturating_sub(h.state.career.xp_of(Job::Warrior));
        h.state.career.award(xp, rules).unwrap();
        h.state
            .career
            .change_main(Job::Beastmaster, context, rules)
            .unwrap();
        if !h.state.career.support().ready() {
            assert!(h.state.career.accept_elder_memories().unwrap());
            let mut bag = crate::inventory::Bag::default();
            for item in crate::support_job::ITEMS {
                assert!(bag.add(item, 1));
                assert_eq!(h.state.career.trade_elder_memories(&mut bag), Some(item));
            }
            assert!(h.state.career.observe_support_zone());
        }
        h.state
            .career
            .select_support(Some(Job::Warrior), context)
            .unwrap();
        assert_eq!(
            h.state.career.support_level_for_selected(rules).unwrap(),
            Some((Job::Warrior, 37))
        );
        h.state
            .party_battle
            .traits
            .adopt(h.state.career, true)
            .unwrap();
        assert_eq!(
            crate::job_traits::chance(h.state.career, crate::job_traits::Trait::DoubleAttack),
            10
        );
        assert!(h.state.inventory.add(Item::TerminalAxe, 1));
        assert!(h
            .state
            .inventory
            .equip(Some(Item::TerminalAxe), h.state.career));
        h.state.health.hp = h.state.resource_caps().hp;
        h.state.practice.as_mut().unwrap().player_hp = h.state.health.hp;
        h
    }

    fn pet_hits(state: &State, recipient: Recipient) -> usize {
        state.battle.entries().iter().filter(|e| matches!(e.kind,
            crate::battle::Kind::PetHit { pet, amount, outgoing: false, .. } if pet == recipient && amount > 0)).count()
    }

    fn proc_with_saved_stream(h: &mut Authority, recipient: Recipient, trigger: Trigger) {
        let before = h.state.pets.hostile().hp();
        for _ in 0..2048 {
            let mut probe = h.state.clone();
            resolve(&mut probe, recipient, trigger).unwrap();
            if probe.pets.hostile().hp() < before {
                h.state = probe;
                return;
            }
            h.state.tactical.skills.roll(100);
        }
        panic!("eligible native extra attack never resolved against the actual pet");
    }

    #[test]
    fn actual_queued_bst_war37_double_attack_uses_pet_hp_native_tp_and_global_recovery() {
        let mut h = bst_war();
        let (recipient, _) = hostile(&mut h);
        let Recipient::HostilePet { owner, generation } = recipient else {
            panic!()
        };
        assert!(send(
            &mut h,
            Command::SelectHostilePet { owner, generation }
        ));
        assert!(send(&mut h, Command::Attack));
        // Arm the actual admitted windup's impact, as the native melee tests do.
        let round = h.state.practice.as_mut().unwrap();
        round.player_swing = Some(14);
        round.cooldown = round.cycle_ticks - 14;
        let recovery = round.cooldown - 1;
        let baseline = h.state.clone();
        let mut rng = baseline.tactical.skills;
        let owner_hp = baseline.practice.unwrap().enemy_hp;
        let enmity = baseline.enmity;
        for _ in 0..2048 {
            h.state = baseline.clone();
            h.state.tactical.skills = rng;
            h.advance(1. / 60.).unwrap();
            if pet_hits(&h.state, recipient) >= 2 {
                assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
                assert_eq!(h.state.practice.unwrap().cooldown, recovery);
                assert_eq!(h.state.enmity, enmity);
                let per_hit = crate::melee_skills::tp_for_delay(h.state.strike_delay());
                assert!(h.state.tactical.amount() >= baseline.tactical.amount() + per_hit * 2);
                assert_eq!(
                    h.state.career.xp_of(Job::Beastmaster),
                    baseline.career.xp_of(Job::Beastmaster)
                );
                return;
            }
            rng.roll(100);
        }
        panic!("real BST/WAR37 queued hand never produced its earned Double Attack");
    }

    #[test]
    fn stale_scene_generation_contact_range_and_recovery_refuse_without_owner_fallback() {
        let mut h = bst_war();
        let (recipient, trigger) = hostile(&mut h);
        recover(&mut h);
        let Recipient::HostilePet { owner, generation } = recipient else {
            panic!()
        };
        let cases = [
            (
                Recipient::HostilePet {
                    owner,
                    generation: generation + 1,
                },
                trigger,
            ),
            (
                recipient,
                Trigger {
                    scene: trigger.scene + 1,
                    ..trigger
                },
            ),
            (
                recipient,
                Trigger {
                    population: trigger.population + 1,
                    ..trigger
                },
            ),
            (
                recipient,
                Trigger {
                    contact: false,
                    ..trigger
                },
            ),
            (
                recipient,
                Trigger {
                    landed: false,
                    ..trigger
                },
            ),
        ];
        for (target, request) in cases {
            let before = h.state.clone();
            resolve(&mut h.state, target, request).unwrap();
            assert_eq!(h.state.tactical, before.tactical);
            assert_eq!(h.state.pets, before.pets);
            assert_eq!(h.state.practice, before.practice);
            assert_eq!(h.state.enmity, before.enmity);
        }
        h.state.player.position += Vec3::X * 20.;
        let before = h.state.clone();
        resolve(&mut h.state, recipient, trigger).unwrap();
        assert_eq!(h.state.tactical, before.tactical);
        assert_eq!(h.state.practice, before.practice);
        assert_eq!(h.state.pets, before.pets);
        h.state.player.position -= Vec3::X * 20.;
        h.state.practice.as_mut().unwrap().cooldown = 0;
        let before = h.state.clone();
        resolve(&mut h.state, recipient, trigger).unwrap();
        assert_eq!(h.state.tactical, before.tactical);
        assert_eq!(h.state.practice, before.practice);
        h.state.practice.as_mut().unwrap().cooldown = 79;
        let p = h.state.player.position + Vec3::X * 0.6;
        h.state.collision = std::sync::Arc::new(CollisionWorld::new([
            [
                [p.x, p.y - 1., p.z - 2.],
                [p.x, p.y + 4., p.z + 2.],
                [p.x, p.y - 1., p.z + 2.],
            ],
            [
                [p.x, p.y - 1., p.z - 2.],
                [p.x, p.y + 4., p.z - 2.],
                [p.x, p.y + 4., p.z + 2.],
            ],
        ]));
        let before = h.state.clone();
        resolve(&mut h.state, recipient, trigger).unwrap();
        assert_eq!(h.state.tactical, before.tactical);
        assert_eq!(h.state.practice, before.practice);
        assert_eq!(h.state.pets, before.pets);
    }

    #[test]
    fn replacing_the_captured_pet_cancels_extras_without_refunding_recovery() {
        let mut h = bst_war();
        let (old, trigger) = hostile(&mut h);
        recover(&mut h);
        assert!(h.state.pets.hostile_mut().retire().is_some());
        let (new, _) = hostile(&mut h);
        assert_ne!(old, new);
        let before = h.state.clone();
        resolve(&mut h.state, old, trigger).unwrap();
        assert_eq!(h.state.pets, before.pets);
        assert_eq!(h.state.tactical, before.tactical);
        assert_eq!(h.state.practice, before.practice);
    }

    #[test]
    fn native_zanshin_uses_true_miss_and_cannot_treat_zero_owner_or_absorbed_damage_as_a_miss() {
        let mut h = samurai_weapon_skill_tests::fixture();
        assert!(send(
            &mut h,
            Command::UseSamuraiAbility(crate::samurai::Ability::Hasso)
        ));
        let (recipient, trigger) = hostile(&mut h);
        recover(&mut h);
        let zero_hit = Trigger {
            positive_physical: false,
            ..trigger
        };
        let before = h.state.clone();
        resolve(&mut h.state, recipient, zero_hit).unwrap();
        assert_eq!(h.state.tactical, before.tactical);
        assert_eq!(h.state.pets, before.pets);
        // This era's native Hasso/Seigan policy never changes a landed hit into
        // the accuracy miss needed by Zanshin.
        assert!(h.state.samurai.active(crate::samurai::Ability::Hasso));
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        let recovery = h.state.practice.unwrap().cooldown;
        let enmity = h.state.enmity;
        let tp = h.state.tactical.amount();
        let missed = Trigger {
            landed: false,
            positive_physical: false,
            ..trigger
        };
        proc_with_saved_stream(&mut h, recipient, missed);
        assert!(pet_hits(&h.state, recipient) > 0);
        assert!(h.state.tactical.amount() > tp);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        assert_eq!(h.state.practice.unwrap().cooldown, recovery);
        assert_eq!(h.state.enmity, enmity);
    }

    #[test]
    fn native_thief_triple_attack_uses_actual_pet_damage_and_existing_recovery() {
        let mut h = physical_authority_tests::ranged_fixture(Job::Thief, 75, None, None, 0);
        h.state
            .party_battle
            .traits_extra
            .adopt(h.state.career, true)
            .unwrap();
        assert!(crate::job_traits_extra::triple_attack_chance(h.state.career) > 0);
        let (recipient, trigger) = hostile(&mut h);
        recover(&mut h);
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        proc_with_saved_stream(&mut h, recipient, trigger);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        assert_eq!(h.state.practice.unwrap().cooldown, 79);
        assert_eq!(
            pet_hits(&h.state, recipient),
            1,
            "existing authored TA admits one extra without recursive procs"
        );
    }

    #[test]
    fn native_kick_requires_the_actual_hand_pair_and_keeps_paid_footwork_delay() {
        let mut h = physical_authority_tests::ranged_fixture(Job::Monk, 75, None, None, 0);
        h.state.party_abilities_available = true;
        h.state.mnk_toolkit.adopt(h.state.career, true).unwrap();
        assert!(send(
            &mut h,
            Command::UseMnkToolkitAbility(crate::mnk_toolkit::Ability::Footwork)
        ));
        let delay = h.state.strike_delay();
        let (recipient, trigger) = hostile(&mut h);
        recover(&mut h);
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        proc_with_saved_stream(&mut h, recipient, trigger);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        assert_eq!(h.state.practice.unwrap().cooldown, 79);
        assert_eq!(h.state.strike_delay(), delay);
        // A real equipped staff removes the hand pair's kick eligibility even
        // while Footwork retains its already-paid saved clock.
        if !h.state.pets.hostile().alive() {
            hostile(&mut h);
        }
        assert!(h.state.inventory.add(Item::OnionStaff, 1));
        assert!(h
            .state
            .inventory
            .equip(Some(Item::OnionStaff), h.state.career));
        assert_eq!(h.state.kick_chance(), 0);
        let recipient = h.state.pets.hostile().recipient().unwrap();
        let before = h.state.clone();
        resolve(&mut h.state, recipient, trigger).unwrap();
        assert_eq!(h.state.tactical, before.tactical);
        assert_eq!(h.state.pets, before.pets);
        assert_eq!(h.state.practice, before.practice);
    }
}
