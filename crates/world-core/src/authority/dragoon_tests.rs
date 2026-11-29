//! Actual Dragoon runtime and paid wyvern lifecycle regression fixtures.
use super::*;
use crate::dragoon::Ability;
use crate::{
    area::{Actor, Binding, Definition, Role},
    limit_break::stars::{world, Phase},
    party::Member,
};
use crate::{
    campaign::Campaign,
    inventory::{Bag, Item},
    jobs::{Career, ChangeContext, Job},
    limit_break::stars,
};
use std::sync::Arc;
pub(super) fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
pub(super) fn step(h: &mut Authority, ticks: usize) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
pub(super) fn fixture() -> Authority {
    at_level(75)
}

pub(super) fn call(h: &mut Authority) -> u32 {
    assert_eq!(h.state.dragoon_ability_blocker(Ability::CallWyvern), None);
    assert!(send(h, Command::UseDragoonAbility(Ability::CallWyvern)));
    step(h, 1);
    assert!(h.state.pets.player().alive() && h.state.pets.player().placed());
    assert_eq!(
        h.state.pets.player().kind(),
        Some(crate::pets::Kind::Wyvern)
    );
    h.state.pets.player().generation()
}

#[test]
fn dragoon_call_pays_twenty_minutes_once_occupied_refusal_and_continue_never_refill() {
    let mut a = fixture();
    let resources = (
        a.state.health,
        a.state.magic.mana,
        a.state.tactical.amount(),
        a.state.wallet,
        a.state.inventory,
        a.state.career,
    );
    let generation = call(&mut a);
    assert_eq!(a.state.dragoon.generation(), generation);
    assert_eq!(a.state.dragoon.recast(Ability::CallWyvern), 1200 * 60 - 1);
    assert_eq!(
        (
            a.state.health,
            a.state.magic.mana,
            a.state.tactical.amount(),
            a.state.wallet,
            a.state.inventory,
            a.state.career
        ),
        resources
    );
    a.state.pets.player_mut().receive_damage(80);
    a.state.pets.player_mut().grant_tp(700);
    a.state.pets.player_mut().pay_clock(7, 600);
    let before = a.checkpoint();
    assert!(!send(
        &mut a,
        Command::UseDragoonAbility(Ability::CallWyvern)
    ));
    assert_eq!(a.checkpoint(), before);
    let mut b = fixture();
    b.restore(before.clone()).unwrap();
    assert_eq!(b.state.pets.player(), a.state.pets.player());
    step(&mut a, 15);
    step(&mut b, 15);
    assert_eq!(a.checkpoint(), b.checkpoint());
}

#[test]
fn full_hp_dismiss_is_checked_before_growth_clamp_shared_panel_matches_job_menu() {
    for panel in [false, true] {
        let mut h = fixture();
        call(&mut h);
        h.state.pets.player_mut().award_wyvern_xp(1000);
        assert!(h.state.pets.player().hp() < h.state.pets.player().caps().hp);
        let paid = h.state.dragoon.recast(Ability::CallWyvern);
        let command = if panel {
            Command::PetOrder(crate::pets::Command::Dismiss)
        } else {
            Command::UseDragoonAbility(Ability::Dismiss)
        };
        assert!(send(&mut h, command));
        assert!(!h.state.pets.player().present());
        assert_eq!(h.state.dragoon.recast(Ability::CallWyvern), paid);
        let cp = h.checkpoint();
        let mut b = fixture();
        b.restore(cp.clone()).unwrap();
        assert!(!send(
            &mut b,
            Command::UseDragoonAbility(Ability::CallWyvern)
        ));
        let mut full = fixture();
        call(&mut full);
        assert!(send(&mut full, command));
        assert_eq!(full.state.dragoon.recast(Ability::CallWyvern), 0);
        let retired = full.state.pets.player().generation();
        assert!(send(
            &mut full,
            Command::UseDragoonAbility(Ability::CallWyvern)
        ));
        assert!(full.state.pets.player().generation() > retired);
    }
}

#[test]
fn spirit_link_pays_real_master_hp_heals_only_actual_missing_pet_hp_and_never_moves_tp() {
    let mut h = fixture();
    call(&mut h);
    h.state.pets.player_mut().receive_damage(100);
    h.state.pets.player_mut().grant_tp(350);
    h.state
        .pets
        .player_mut()
        .apply_status(crate::pets::Status::Poison, 1800, 3);
    let player = h.state.health.hp;
    let hp = h.state.pets.player().hp();
    let tp = h.state.pets.player().tp();
    let cost = h.state.dragoon_spirit_link_hp_cost();
    assert_eq!(cost, 50);
    assert!(send(
        &mut h,
        Command::UseDragoonAbility(Ability::SpiritLink)
    ));
    assert_eq!(h.state.health.hp, player - cost);
    assert_eq!(h.state.pets.player().hp(), hp + 100);
    assert_eq!(h.state.pets.player().tp(), tp);
    assert_eq!(h.state.tactical.amount(), 0);
    assert_eq!(
        h.state.pets.player().remaining(crate::pets::Status::Poison),
        0
    );
    let cp = h.checkpoint();
    let mut b = fixture();
    b.restore(cp.clone()).unwrap();
    assert!(!send(
        &mut b,
        Command::UseDragoonAbility(Ability::SpiritLink)
    ));
    assert_eq!(b.checkpoint(), cp);
}

#[test]
fn spirit_surge_absorbs_exact_generation_resources_pays_sp_and_travel_candidate_clamps_without_mutation(
) {
    let mut h = fixture();
    call(&mut h);
    h.state.pets.player_mut().award_wyvern_xp(1000);
    h.state.pets.player_mut().receive_damage(70);
    h.state.pets.player_mut().grant_tp(1234);
    h.state.health.hp = h.state.health.hp.saturating_sub(160);
    sync_player_hp(&mut h.state);
    let pet = h.state.pets.player();
    let hp = h.state.health.hp;
    let cap = h.state.resource_caps().hp;
    assert!(send(
        &mut h,
        Command::UseDragoonAbility(Ability::SpiritSurge)
    ));
    let bonus = pet.caps().hp / 5;
    assert_eq!(h.state.resource_caps().hp, cap + bonus);
    assert_eq!(h.state.health.hp, hp + pet.hp().min(cap + bonus - hp));
    assert_eq!(h.state.tactical.amount(), 1234);
    assert!(!h.state.pets.player().present());
    assert_eq!(h.state.shared_special_recast(), 7200 * 60);
    assert!(!send(
        &mut h,
        Command::UseDragoonAbility(Ability::CallWyvern)
    ));
    let live = h.checkpoint();
    let outgoing = h.pet_departure_checkpoint().unwrap();
    assert_eq!(h.checkpoint(), live);
    assert_eq!(outgoing.dragoon.surge_remaining(), 0);
    assert_eq!(outgoing.dragoon.recast(Ability::SpiritSurge), 7200 * 60);
    assert!(outgoing.health.hp <= checkpoint_resource_caps(&outgoing).hp);
    let mut b = fixture();
    b.restore(live.clone()).unwrap();
    step(&mut h, 1);
    step(&mut b, 1);
    assert_eq!(h.checkpoint(), b.checkpoint());
}

#[test]
fn natural_spirit_surge_expiry_clamps_only_lost_hp_cap_and_continue_preserves_mp_and_paid_clock() {
    let mut h = fixture();
    earned_support(&mut h, Job::WhiteMage);
    call(&mut h);
    assert!(send(&mut h, Command::PetOrder(crate::pets::Command::Stay)));
    // A trusted settled encounter keeps this expiry test free of unrelated
    // combat damage. Resource changes still come from the actual paid Surge.
    if let Some(mut round) = h.state.practice {
        round.finish(crate::practice::Outcome::Stopped);
        h.state.area_combat.resolve(Some(round));
        h.state.practice = Some(round);
    }
    h.state.auto_attack = None;
    let base_cap = h.state.resource_caps().hp;
    h.state.health.hp = base_cap;
    sync_player_hp(&mut h.state);
    h.state.magic.mana = h.state.resource_caps().mp;
    assert!(h.state.magic.mana > 0);
    let mp = h.state.magic.mana;
    assert!(send(
        &mut h,
        Command::UseDragoonAbility(Ability::SpiritSurge)
    ));
    assert!(h.state.health.hp > base_cap);
    let remaining = h.state.dragoon.surge_remaining();
    assert!(remaining > 1);
    step(&mut h, remaining as usize - 1);
    assert_eq!(h.state.dragoon.surge_remaining(), 1);
    assert!(h.state.health.hp > base_cap);
    let before = h.checkpoint();
    let paid = h.state.dragoon.recast(Ability::SpiritSurge);
    let mut continued = fixture();
    continued.restore(before.clone()).unwrap();
    step(&mut h, 1);
    step(&mut continued, 1);
    assert_eq!(h.checkpoint(), continued.checkpoint());
    assert_eq!(h.state.dragoon.surge_remaining(), 0);
    assert_eq!(h.state.resource_caps().hp, base_cap);
    assert_eq!(h.state.health.hp, base_cap);
    assert_eq!(h.state.magic.mana, mp);
    assert_eq!(h.state.dragoon.recast(Ability::SpiritSurge), paid - 1);
    if let Some(round) = h.state.practice {
        assert_eq!(round.player_hp, h.state.health.hp);
    }
}

fn polearm_ws(h: &mut Authority) {
    let spear = Item::decode(16832).unwrap();
    assert!(h.state.inventory.add(spear, 1));
    assert!(send(
        h,
        Command::EquipSlot {
            slot: crate::loadout::Slot::Main,
            item: Some(spear)
        }
    ));
    h.state
        .tactical
        .skills
        .adopt_extension(h.state.career, true)
        .unwrap();
    for _ in 0..256 {
        if h.state
            .tactical
            .skills
            .effective(h.state.career, crate::melee_skills::Skill::Polearm)
            >= 5
        {
            break;
        }
        h.state
            .tactical
            .skills
            .train(h.state.career, crate::melee_skills::Skill::Polearm, 75);
    }
    h.state
        .weapon_skills
        .adopt(
            h.state.career,
            h.state.party_battle.physical,
            h.state.tactical.skills,
            true,
        )
        .unwrap();
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    let p = control_position(&h.state, enemy).unwrap();
    h.state.player = Player::new(p + Vec3::Z * 2.);
    h.state.selected_target = Some(enemy);
    h.state.tactical.weapon_skill_return(1500);
}

#[test]
fn actual_multihit_master_ws_reserves_one_breath_during_melee_recovery_and_continue_spends_once() {
    use crate::{
        dragoon::BreathKind,
        pets::{Order, Target},
        weapon_skills::Id,
    };
    let mut a = fixture();
    polearm_ws(&mut a);
    call(&mut a);
    let enemy = a.state.practice.unwrap().opponent.npc_id();
    let position = control_position(&a.state, enemy).unwrap() + Vec3::X * 1.2;
    a.state.pets.player_mut().set_position(position, 0.);
    a.state
        .pets
        .player_mut()
        .set_target(Some(Target::Enemy(enemy)));
    a.state.pets.player_mut().set_order(Order::Attack);
    step(&mut a, 1);
    assert!(a.state.pets.player().pending().is_some());
    a.state.pets.player_mut().grant_tp(800);
    let paid = a.state.pets.player().tp();
    assert_eq!(a.state.weapon_skill_blocker(Id::DoubleThrust), None);
    assert!(send(&mut a, Command::UseWeaponSkill(Id::DoubleThrust)));
    let receipt = a
        .state
        .dragoon
        .payment()
        .expect("actual completed multi-hit WS reserves one breath");
    assert_eq!(receipt.paid_tp, paid);
    assert!(!receipt.started);
    assert_eq!(a.state.pets.player().tp(), 0);
    assert!(receipt.kind != BreathKind::Healing);
    let cp = a.checkpoint();
    let mut b = fixture();
    b.restore(cp.clone()).unwrap();
    step(&mut a, 620);
    step(&mut b, 620);
    assert_eq!(a.checkpoint(), b.checkpoint());
    let hits = a
        .state
        .battle
        .entries()
        .iter()
        .filter(|e| matches!(e.kind, crate::battle::Kind::WyvernBreath { .. }))
        .count();
    assert_eq!(
        hits, 1,
        "Two WS hits must not produce two breath reservations"
    );
    assert!(a.state.dragoon.payment().is_none());
}

#[test]
fn paid_healing_mode_spell_uses_real_earned_support_and_interruption_never_triggers_breath() {
    use crate::spellbook::Spell;
    let mut a = fixture();
    earned_support(&mut a, Job::WhiteMage);
    learn_earned_cure(&mut a);
    call(&mut a);
    assert!(send(&mut a, Command::PetOrder(crate::pets::Command::Stay)));
    a.state.health.hp = a.state.resource_caps().hp / 5;
    a.state.magic.mana = a.state.resource_caps().mp;
    sync_player_hp(&mut a.state);
    assert!(a.state.magic.mana >= Spell::Cure.definition().mp);
    a.state.pets.player_mut().grant_tp(500);
    let mp = a.state.magic.mana;
    assert!(send(&mut a, Command::CastReal(Spell::Cure)));
    assert_eq!(a.state.magic.mana, mp - Spell::Cure.definition().mp);
    let cast = a
        .state
        .dragoon
        .master()
        .expect("native paid spell captures original wyvern");
    assert_eq!(cast.generation, a.state.pets.player().generation());
    let cp = a.checkpoint();
    let mut b = fixture();
    b.restore(cp.clone()).unwrap();
    step(&mut a, usize::from(Spell::Cure.definition().casting_ticks));
    step(&mut b, usize::from(Spell::Cure.definition().casting_ticks));
    assert_eq!(a.checkpoint(), b.checkpoint());
    assert!(a.state.dragoon.payment().is_some());
    let before = a.state.health.hp;
    step(&mut a, 100);
    assert!(a.state.health.hp > before);
    let mut canceled = fixture();
    earned_support(&mut canceled, Job::WhiteMage);
    canceled.restore(cp.clone()).unwrap();
    assert!(send(
        &mut canceled,
        Command::Input {
            movement: Vec2::X,
            yaw: 0.
        }
    ));
    step(&mut canceled, 2);
    assert!(canceled.state.real_magic.cast().is_none());
    assert!(canceled.state.dragoon.master().is_none());
    assert!(canceled.state.dragoon.payment().is_none());
    assert_eq!(canceled.state.magic.mana, mp - Spell::Cure.definition().mp);
}

fn learn_earned_cure(h: &mut Authority) {
    use crate::spellbook::{Scroll, Spell};
    let context = ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    if let Some(mut round) = h.state.practice {
        round.finish(crate::practice::Outcome::Stopped);
        h.state.area_combat.resolve(Some(round));
        h.state
            .area_motion
            .resolve(h.state.area.as_deref(), &h.state.area_combat, Some(round));
    }
    h.state.practice = None;
    h.state.auto_attack = None;
    if h.state.inventory.weapon.is_some() {
        assert!(send(
            h,
            Command::EquipSlot {
                slot: crate::loadout::Slot::Main,
                item: None
            }
        ));
    }
    h.state.career.select_support(None, context).unwrap();
    let rules = crate::job_content::rules_for(h.state.career).unwrap();
    assert!(h
        .state
        .career
        .change_main(Job::WhiteMage, context, rules)
        .unwrap());
    h.state.party_battle.reconcile_level(h.state.career);
    h.state.health.hp = h.state.resource_caps().hp;
    h.state.magic.mana = h.state.resource_caps().mp;
    h.state.real_magic.adopt(h.state.career).unwrap();
    assert!(h.state.inventory.add(Item::CureScroll, 1));
    assert_eq!(h.state.real_scroll_learning_blocker(Scroll::Cure), None);
    assert!(send(h, Command::LearnRealScroll(Scroll::Cure)));
    assert!(h
        .state
        .career
        .change_main(Job::Dragoon, context, rules)
        .unwrap());
    assert!(h
        .state
        .career
        .select_support(Some(Job::WhiteMage), context)
        .unwrap());
    h.state.party_battle.reconcile_level(h.state.career);
    h.state.health.hp = h.state.resource_caps().hp;
    h.state.magic.mana = h.state.resource_caps().mp;
    assert!(h.state.real_magic.knows(h.state.career, Spell::Cure));
}

#[test]
fn actual_healing_breath_skips_legal_legacy_companion_without_modern_actor_caps() {
    use crate::spellbook::Spell;
    let mut a = fixture();
    earned_support(&mut a, Job::WhiteMage);
    learn_earned_cure(&mut a);
    a.state
        .career
        .recruit_companion(Member::SanDoriaHealer)
        .unwrap();
    a.state
        .career
        .invite_companion(Member::SanDoriaHealer)
        .unwrap();
    // Keep the adopted player formula contexts, while retaining the legal
    // legacy companion roster without a modern NPC actor/toolkit book.
    let old = a.state.party_battle;
    let mut legacy = crate::party_battle::State::default();
    legacy.attributes = old.attributes;
    legacy.race_attributes = old.race_attributes;
    legacy.physical = old.physical;
    if old.tiered_magic() {
        legacy.adopt_tiered_magic().unwrap();
    }
    if old.additional_enabled() {
        legacy
            .restore_additional(&old.encode_additional(), a.state.career, None)
            .unwrap();
    }
    a.state.party_battle = legacy;
    assert!(!a.state.party_battle.used());
    assert!(a.state.career.party().is_active(Member::SanDoriaHealer));
    call(&mut a);
    a.state.pets.player_mut().grant_tp(800);
    a.state.health.hp = 1;
    sync_player_hp(&mut a.state);
    a.state.magic.mana = a.state.resource_caps().mp;
    let mp = a.state.magic.mana;
    assert!(send(&mut a, Command::CastReal(Spell::Cure)));
    assert_eq!(a.state.magic.mana, mp - Spell::Cure.definition().mp);
    step(&mut a, usize::from(Spell::Cure.definition().casting_ticks));
    let payment = a
        .state
        .dragoon
        .payment()
        .expect("Real completed Cure reserves a master-only available healing recipient");
    assert_eq!(
        payment.target,
        crate::pets::Target::Friendly(crate::pets::Recipient::Player)
    );
    assert_eq!(payment.paid_tp, 800);
    assert!(!a.state.party_battle.used());
    let cp = a.checkpoint();
    let mut b = fixture();
    b.restore(cp.clone()).unwrap();
    let hp = a.state.health.hp;
    step(&mut a, 100);
    step(&mut b, 100);
    assert_eq!(a.checkpoint(), b.checkpoint());
    assert!(a.state.health.hp > hp);
    assert!(
        !a.state.party_battle.used(),
        "Breath must not invent independent companion actors"
    );
}

#[test]
fn empathy_rank_five_copies_actual_buffs_and_regen_changes_fighter_cycle_damage_and_paid_continue()
{
    use crate::spellbook::Spell;
    let mut h = fixture();
    call(&mut h);
    for _ in 0..5 {
        h.state.merits.earn(100000);
        h.state
            .dragoon_rewards
            .spend(
                h.state.career,
                &mut h.state.merits,
                crate::dragoon_rewards::Merit::Empathy,
            )
            .unwrap();
    }
    // Trusted incoming party buffs, with their real remaining clocks/pool.
    h.state.real_magic.adopt_support(h.state.career).unwrap();
    assert!(h.state.real_magic.effects.apply(0, Spell::Protect));
    assert!(h.state.real_magic.effects.apply(0, Spell::Shell));
    assert!(h.state.real_magic.effects.apply(0, Spell::Haste));
    assert!(h.state.real_magic.effects.apply(0, Spell::Regen));
    h.state
        .party_battle
        .absorption
        .adopt(h.state.career, true)
        .unwrap();
    assert!(h.state.party_battle.absorption.apply(0, 100, 600));
    for tick in 0..17 {
        h.state.real_magic.effects.tick(tick);
        h.state.party_battle.absorption.tick();
    }
    let before = pet_actions::fighter_with_effects(&h.state, h.state.pets.player()).unwrap();
    let hp = h.state.health.hp;
    assert_eq!(h.state.dragoon_spirit_link_hp_cost(), 0);
    assert!(send(
        &mut h,
        Command::UseDragoonAbility(Ability::SpiritLink)
    ));
    assert_eq!(
        h.state.health.hp, hp,
        "FullHP Empathy cannot manufacture healing or payment"
    );
    let pet = h.state.pets.player();
    assert_eq!(
        pet.benefit(Spell::Protect).remaining,
        crate::support_magic::duration(Spell::Protect) - 17
    );
    assert_eq!(pet.benefit(Spell::Stoneskin).pool, 100);
    assert!(
        pet_actions::fighter_with_effects(&h.state, pet)
            .unwrap()
            .defense
            > before.defense
    );
    assert!(pet.melee_cycle(pet.profile().unwrap().cycle) < pet.profile().unwrap().cycle);
    assert!(pet.magical_damage(100) < 100);
    let current = pet.hp();
    assert_eq!(
        beastmaster_actions::hurt_player_pet(&mut h.state, 60, false),
        0
    );
    assert_eq!(h.state.pets.player().hp(), current);
    assert_eq!(h.state.pets.player().benefit(Spell::Stoneskin).pool, 40);
    assert_eq!(
        beastmaster_actions::hurt_player_pet(&mut h.state, 60, false),
        20
    );
    assert_eq!(
        h.state.pets.player().benefit(Spell::Regen).spell,
        Some(Spell::Regen)
    );
    assert!(send(&mut h, Command::PetOrder(crate::pets::Command::Stay)));
    let pet_hp = h.state.pets.player().hp();
    let tp = h.state.pets.player().tp();
    step(&mut h, 179);
    assert_eq!(h.state.pets.player().hp(), pet_hp);
    let cp = h.checkpoint();
    let mut b = fixture();
    b.restore(cp.clone()).unwrap();
    assert_eq!(b.state.pets.player(), h.state.pets.player());
    step(&mut h, 1);
    step(&mut b, 1);
    assert_eq!(h.checkpoint(), b.checkpoint());
    assert!(
        h.state.pets.player().hp() > pet_hp,
        "Fifth Empathy rank has an actual Regen consumer"
    );
    assert_eq!(h.state.pets.player().tp(), tp);
}

#[test]
fn super_jump_temporarily_protects_actual_wyvern_without_erasing_its_independent_hate() {
    use crate::pets::{Recipient, Target};
    let mut h = fixture();
    call(&mut h);
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    let position = control_position(&h.state, enemy).unwrap();
    h.state.player = Player::new(position + Vec3::Z * 2.);
    h.state.selected_target = Some(enemy);
    h.state
        .pets
        .player_mut()
        .set_enmity(enemy, 250, 400)
        .unwrap();
    let own = h.state.pets.player().recipient().unwrap();
    assert!(send(&mut h, Command::UseDragoonAbility(Ability::SuperJump)));
    assert!(!dragoon_actions::targetable(&h.state, Recipient::Player));
    assert!(!dragoon_actions::targetable(&h.state, own));
    assert_eq!(h.state.pets.player().enmity_entry(enemy), Some((250, 400)));
    pet_actions::settle_lifecycle(&mut h.state).unwrap();
    assert_eq!(h.state.pets.player().enmity_entry(enemy), Some((250, 400)));
    assert!(pet_actions::target_position(&h.state, Target::Friendly(own)).is_none());
    let mut round = h.state.practice.unwrap();
    round.enemy_swing = Some(14);
    let rng = h.state.tactical.skills;
    assert!(!pet_actions::enemy_check(&mut h.state, round, None, true, false).unwrap());
    assert_eq!(
        h.state.tactical.skills, rng,
        "Airborne refusal occurs before an accuracy draw"
    );
    let cp = h.checkpoint();
    let mut b = fixture();
    b.restore(cp.clone()).unwrap();
    step(&mut h, 181);
    step(&mut b, 181);
    assert_eq!(h.checkpoint(), b.checkpoint());
    assert!(dragoon_actions::targetable(&h.state, Recipient::Player));
}

#[test]
fn real_master_rest_pulses_restore_wyvern_at_full_master_resources_and_pause_never_advances() {
    let mut h = fixture();
    call(&mut h);
    if let Some(mut round) = h.state.practice {
        round.finish(crate::practice::Outcome::Stopped);
        h.state.area_combat.resolve(Some(round));
        h.state.practice = Some(round);
    }
    h.state.pets.player_mut().cancel_action();
    h.state.pets.player_mut().set_target(None);
    h.state
        .pets
        .player_mut()
        .set_order(crate::pets::Order::Stay);
    h.state.pets.player_mut().receive_damage(100);
    let hp = h.state.pets.player().hp();
    assert!(wyvern_actions::rest_needed(&h.state));
    assert!(send(&mut h, Command::Rest));
    step(&mut h, 120);
    assert!(h.state.pets.player().hp() > hp);
    assert!(h.state.health.resting.is_some());
    let cp = h.checkpoint();
    assert!(checkpoint_wyvern_rest_needed(&cp));
    let mut invalid = cp.clone();
    invalid.pets.player_mut().heal(u16::MAX);
    assert!(!checkpoint_wyvern_rest_needed(&invalid));
    let mut invalid = cp.clone();
    invalid.pets.player_mut().retire();
    assert!(!checkpoint_wyvern_rest_needed(&invalid));
    let (scene, population) = pet_actions::scene(&h.state);
    invalid
        .pets
        .player_mut()
        .admit(
            crate::pets::Admission::called(crate::pets::Owner::Player, 3, 75, scene, population)
                .unwrap(),
        )
        .unwrap();
    invalid
        .pets
        .player_mut()
        .place(scene, population, cp.pets.player().position(), 0.);
    invalid.pets.player_mut().receive_damage(10);
    assert_ne!(invalid.pets.player().generation(), cp.dragoon.generation());
    assert!(!checkpoint_wyvern_rest_needed(&invalid));
    let mut b = fixture();
    b.restore(cp.clone()).unwrap();
    assert!(send(&mut h, Command::TogglePause));
    let paused = h.checkpoint();
    step(&mut h, 120);
    assert_eq!(h.checkpoint(), paused);
    assert!(send(&mut h, Command::TogglePause));
    step(&mut h, 120);
    step(&mut b, 120);
    assert_eq!(h.checkpoint(), b.checkpoint());
}
fn at_level(level: u8) -> Authority {
    let mut h = physical_authority_tests::ranged_fixture_with_stars(
        Job::Dragoon,
        level,
        None,
        None,
        0,
        level > 70,
    );
    // This private world includes the complete shipped WS and shared merit
    // catalogs; character adoption remains a separate earned-state gate.
    crate::weapon_skills::validate_definition().unwrap();
    crate::party_abilities::validate_definition().unwrap();
    crate::enmity::validate_definition().unwrap();
    h.state.weapon_skills_available = true;
    h.state.party_abilities_available = true;
    if level > 70 {
        // The trusted high-level baseline retains the same earned Stars path
        // that a normal character must prove before a level75 Continue.
        let mut c = Career::start_campaign_encounters(Job::Dragoon, Campaign::SanDoria).unwrap();
        for unlock in [
            Career::unlock_first_limit_break,
            Career::unlock_mountains,
            Career::unlock_crests,
            Career::unlock_clouds,
        ] {
            unlock(&mut c).unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(70)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        let mut progress = stars::Progress::default();
        progress.adopt(c, true, true).unwrap();
        progress.accept(c, true).unwrap();
        let mut bag = Bag::default();
        bag.add(Item::DragoonTestimony, 1);
        assert!(progress.invite(c, bag));
        assert!(progress.admit(&mut c, 139, &mut bag));
        assert!(progress.engage());
        assert!(progress.damage_resolved(true, stars::DRAGOON_TRIAL.hp / 5));
        assert!(progress.leave(&mut c).unwrap());
        assert!(progress.report(&mut c).unwrap());
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap()
                - c.xp_of(Job::Dragoon),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        h.state.stars = progress;
        h.state.limit_break = crate::limit_break::completed_fixture_progress();
        if !h.state.royal_mission.enabled() {
            h.state.royal_mission.adopt(true, true).unwrap();
        }
    }
    if !h.state.career.encounters_enabled() {
        h.state
            .career
            .adopt_encounters(ChangeContext {
                at_job_change_location: true,
                alive: true,
                ..Default::default()
            })
            .unwrap();
        let opponent = h.state.practice.unwrap().opponent;
        h.state.practice = Some(
            crate::practice::Round::for_career(opponent, h.state.health.hp, h.state.career)
                .unwrap(),
        );
    }
    h.state.area_motion = crate::area_motion::Motion::from_population(
        h.state.area.as_ref().unwrap(),
        &h.state.area_combat,
        h.state.practice,
    );
    h
}

pub(super) fn earned_support(h: &mut Authority, job: Job) {
    let context = ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    if !h.state.career.support().ready() {
        h.state.career.accept_elder_memories().unwrap();
        let mut bag = Bag::default();
        for item in crate::support_job::ITEMS {
            bag.add(item, 1);
            h.state.career.trade_elder_memories(&mut bag);
        }
        h.state.career.observe_support_zone();
    }
    h.state.career.select_support(None, context).unwrap();
    h.state
        .career
        .change_main(
            job,
            context,
            crate::job_content::rules_for(h.state.career).unwrap(),
        )
        .unwrap();
    let target = crate::campaign::progression()
        .unwrap()
        .threshold(37)
        .unwrap();
    h.state
        .career
        .award(
            target.saturating_sub(h.state.career.xp_of(job)),
            crate::job_content::rules_for(h.state.career).unwrap(),
        )
        .unwrap();
    h.state
        .career
        .change_main(
            Job::Dragoon,
            context,
            crate::job_content::rules_for(h.state.career).unwrap(),
        )
        .unwrap();
    assert!(h.state.career.select_support(Some(job), context).unwrap());
    h.state.health.hp = h.state.resource_caps().hp;
    if let Some(round) = h.state.practice.as_mut() {
        round
            .sync_character(h.state.career, h.state.health.hp)
            .unwrap();
    }
}

fn maat_floor(x: f32, z: f32) -> f32 {
    let warrior = world::opponent(Job::Warrior).home;
    let black = world::opponent(Job::BlackMage).home;
    let arena = world::for_job(Job::Dragoon);
    let x_slope = (black.y - warrior.y) / (black.x - warrior.x);
    if z <= arena.arrival.z {
        warrior.y
            + x_slope * (x - warrior.x)
            + (arena.arrival.y - warrior.y) * (z - warrior.z) / (arena.arrival.z - warrior.z)
    } else {
        arena.arrival.y
            + x_slope * (x - warrior.x)
            + (arena.exit_home.y - arena.arrival.y) * (z - arena.arrival.z)
                / (arena.exit_home.z - arena.arrival.z)
    }
}

pub(super) fn maat_host() -> Authority {
    let arena = *world::for_job(Job::Dragoon);
    let mut triangles = Vec::new();
    let mut patch = |x0: f32, x1: f32, z0: f32, z1: f32, height: &dyn Fn(f32, f32) -> f32| {
        let p = |x, z| [x, height(x, z), z];
        triangles.push([p(x0, z0), p(x1, z1), p(x1, z0)]);
        triangles.push([p(x0, z0), p(x0, z1), p(x1, z1)]);
    };
    patch(-175., -135., 100., arena.arrival.z, &maat_floor);
    patch(-175., -135., arena.arrival.z, 155., &maat_floor);
    patch(-550., -500., -230., -190., &|x, _| {
        arena.circle_home.y
            + (arena.lobby.y - arena.circle_home.y) * (x - arena.circle_home.x)
                / (arena.lobby.x - arena.circle_home.x)
    });
    let spawn = Vec3::new(-156., maat_floor(-156., 120.), 120.);
    let mut actors: Vec<_> = world::opponents()
        .iter()
        .filter(|row| stars::trial(row.job).ordinal == arena.ordinal)
        .map(|row| Actor {
            id: row.actor,
            source_row: 1,
            name: "Retained Maat fixture".into(),
            role: Role::Hostile,
            home: row.home,
            radius: 0.3,
            height: 1.8,
        })
        .collect();
    for (id, home) in [
        (arena.circle, arena.circle_home),
        (arena.exit, arena.exit_home),
    ] {
        actors.push(Actor {
            id,
            source_row: 1,
            name: "Battlefield service".into(),
            role: Role::Interactable,
            home,
            radius: 0.3,
            height: 1.8,
        });
    }
    for (index, actor) in actors.iter_mut().enumerate() {
        actor.source_row = index as u32 + 1;
    }
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: arena.scene,
                area_ordinal: arena.ordinal,
                entity_slot: 6720 + u32::from(arena.ordinal),
                entity_source: 1,
                area_source: 1,
            },
            actors,
            spawn,
        )
        .unwrap(),
    );
    world::validate_area(&area).unwrap();
    let mut host = Authority::new_area(
        CollisionWorld::new(triangles),
        spawn.xz(),
        arena.scene,
        area.clone(),
    )
    .unwrap()
    .with_character_storage()
    .unwrap()
    .with_clouds_content(true)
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
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_defense_content(true)
    .unwrap()
    .with_ranged_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap();
    // Ordinary prerequisite fixture. No trial state, opponent or payment is
    // injected after admission: the authority owns those transitions below.
    host = host.with_party_ability_content(true).unwrap();
    let mut career = Career::start_campaign_encounters(Job::Dragoon, Campaign::SanDoria).unwrap();
    for unlock in [
        Career::unlock_first_limit_break,
        Career::unlock_mountains,
        Career::unlock_crests,
        Career::unlock_clouds,
    ] {
        unlock(&mut career).unwrap();
    }
    career
        .award(
            crate::campaign::progression()
                .unwrap()
                .threshold(66)
                .unwrap(),
            crate::job_content::rules_for(career).unwrap(),
        )
        .unwrap();
    career.recruit_companion(Member::SanDoriaHealer).unwrap();
    career.invite_companion(Member::SanDoriaHealer).unwrap();
    let mut cp = host.checkpoint();
    cp.career = career;
    cp.inventory = Bag::default();
    assert!(cp.inventory.add(Item::DragoonTestimony, 1));
    {
        let cp = cp.data_mut();
        cp.inventory.enable_loadout(career, cp.journey).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.wallet = cp.wallet.prepare();
    }
    cp.real_magic.adopt(career).unwrap();
    cp.real_magic.adopt_party(career).unwrap();
    cp.real_magic.adopt_support(career).unwrap();
    cp.party_battle = crate::party_battle::State::adopt(career).unwrap();
    cp.party_battle.adopt_tiered_magic().unwrap();
    cp.tactical = crate::tactical::Tactical::start(career).unwrap();
    cp.tactical.adopt_melee(career, [0; 4]).unwrap();
    crate::melee_skills::project_studies(&mut cp);
    cp.tactical.abilities.adopt(career, true).unwrap();
    cp.real_magic.adopt_control(career, true).unwrap();
    cp.royal_mission.adopt(true, true).unwrap();
    cp.special.adopt(career, true).unwrap();
    cp.afflictions.adopt(career, true).unwrap();
    {
        let cp = cp.data_mut();
        cp.party_battle
            .attributes
            .adopt(career, cp.inventory, true)
            .unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.party_battle
            .physical
            .adopt(career, cp.party_battle.attributes, cp.tactical.skills, true)
            .unwrap();
    }
    cp.limit_break = crate::limit_break::completed_fixture_progress();
    cp.stars.adopt(career, true, true).unwrap();
    assert!(cp.stars.accept(career, true).unwrap());
    {
        let cp = cp.data_mut();
        assert!(cp.stars.invite(career, cp.inventory));
    }
    cp.steal.adopt(career, true).unwrap();
    cp.steal_claims = crate::steal::Claims::new(&area);
    cp.health.hp = crate::resources::caps(career).hp - 20;
    cp.magic.mana = crate::resources::caps(career).mp;
    host.restore(cp.clone()).unwrap();
    host
}

#[test]
fn dragoon_testimony_ordinary_reward_path_rejects_full_bag_and_repeated_rewards() {
    use crate::practice::{Opponent, Outcome, Round};
    let source = stars::DRAGOON_SOURCE_ROW;
    let original = maat_host();
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|row| row.area == source.ordinal)
        .unwrap()
        .scene;
    // A trusted resolved-round fixture supplies one real kill; ordinary frame
    // advancement below proves the terminal round cannot be rewarded again.
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: source.ordinal,
                entity_slot: 6882,
                entity_source: 1,
                area_source: 1,
            },
            vec![Actor {
                id: source.actor,
                source_row: 191,
                name: "Orcish Zerker".into(),
                home: Vec3::new(0., 0., 2.),
                role: Role::Hostile,
                radius: 0.3,
                height: 1.8,
            }],
            Vec3::ZERO,
        )
        .unwrap(),
    );
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        Vec2::ZERO,
        scene,
        area.clone(),
    )
    .unwrap()
    .with_character_storage()
    .unwrap()
    .with_clouds_content(true)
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
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_defense_content(true)
    .unwrap()
    .with_ranged_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap();
    let mut cp = original.checkpoint();
    assert!(cp.inventory.remove(Item::DragoonTestimony, 1));
    cp.position = Vec3::ZERO;
    cp.motion = Default::default();
    cp.area_identity = area.identity();
    cp.area_combat = crate::area_combat::Population::new(&area);
    {
        let cp = cp.data_mut();
        cp.area_motion = crate::area_motion::Motion::from_population(&area, &cp.area_combat, None);
    }
    cp.steal_claims = crate::steal::Claims::new(&area);
    cp.party_battle.arrive();
    cp.field_magic.arrive();
    h.restore(cp.clone()).unwrap();
    let set_win = |h: &mut Authority| {
        let mut round = Round::for_career(
            Opponent::Area(source.actor),
            h.state.health.hp,
            h.state.career,
        )
        .unwrap();
        round.enemy_hp = 0;
        round.finish(Outcome::Won);
        h.state.practice = Some(round);
        let wins = u64::from(h.state.progression.wins + 1);
        let tick = (0..1000u64)
            .find(|tick| {
                let roll = tick.wrapping_mul(0x9e3779b97f4a7c15)
                    ^ wins.rotate_left(23)
                    ^ u64::from(source.actor);
                roll.is_multiple_of(source.chance)
            })
            .unwrap();
        h.state.clock = crate::clock::WorldClock::decode(tick).unwrap();
    };
    set_win(&mut h);
    award_victory(&mut h.state).unwrap();
    assert_eq!(h.state.inventory.count(Item::DragoonTestimony), 1);
    let paid = h.state.progression.wins;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.progression.wins, paid);
    assert_eq!(h.state.inventory.count(Item::DragoonTestimony), 1);
    assert!(h.state.inventory.remove(Item::DragoonTestimony, 1));
    for id in 0..=40_140 {
        if h.state.inventory.used() == h.state.inventory.capacity() {
            break;
        }
        let Ok(item) = Item::decode(id) else { continue };
        if item != Item::DragoonTestimony {
            h.state.inventory.add(item, 1);
        }
    }
    assert_eq!(h.state.inventory.used(), h.state.inventory.capacity());
    set_win(&mut h);
    award_victory(&mut h.state).unwrap();
    assert_eq!(h.state.inventory.count(Item::DragoonTestimony), 0);
    assert!(h.state.battle.entries().iter().any(|e| matches!(
        e.kind,
        crate::battle::Kind::NationMissionItem {
            item: Item::DragoonTestimony,
            received: false
        }
    )));
    let xp = h.state.career.xp_of(Job::Dragoon);
    let wins = h.state.progression.wins;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.career.xp_of(Job::Dragoon), xp);
    assert_eq!(h.state.progression.wins, wins);
    assert_eq!(h.state.inventory.count(Item::DragoonTestimony), 0);
    assert_eq!(
        h.state
            .battle
            .entries()
            .iter()
            .filter(|entry| matches!(
                entry.kind,
                crate::battle::Kind::NationMissionItem {
                    item: Item::DragoonTestimony,
                    received: true
                }
            ))
            .count(),
        1
    );
}

#[test]
fn dragoon_trial_actual_owner_hit_wins_once_clears_npc_pet_retains_paid_wyvern_and_reports_cap75() {
    let mut h = maat_host();
    // Harpoon is a native polearm family weapon. Adopt that existing family
    // contract before requesting equipment, while still outside the trial.
    h.state
        .tactical
        .skills
        .adopt_extension(h.state.career, true)
        .unwrap();
    let spear = Item::decode(16832).unwrap();
    if h.state.inventory.count(spear) == 0 {
        assert!(h.state.inventory.add(spear, 1));
    }
    if h.state.inventory.weapon != Some(spear) {
        assert_eq!(
            h.state
                .slot_equipment_blocker(crate::loadout::Slot::Main, Some(spear)),
            None
        );
        assert!(send(
            &mut h,
            Command::EquipSlot {
                slot: crate::loadout::Slot::Main,
                item: Some(spear)
            }
        ));
    }
    for _ in 0..256 {
        if h.state
            .tactical
            .skills
            .effective(h.state.career, crate::melee_skills::Skill::Polearm)
            >= 5
        {
            break;
        }
        h.state
            .tactical
            .skills
            .train(h.state.career, crate::melee_skills::Skill::Polearm, 66);
    }
    let own = call(&mut h);
    h.state.pets.player_mut().receive_damage(70);
    h.state.pets.player_mut().grant_tp(600);
    h.state.pets.player_mut().pay_clock(6, 400);
    let pools = (h.state.pets.player().hp(), h.state.pets.player().tp());
    assert!(h.admit_stars_trial().unwrap());
    assert_eq!(h.state.pets.player().generation(), own);
    assert_eq!(
        (h.state.pets.player().hp(), h.state.pets.player().tp()),
        pools
    );
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::DRAGOON_MAAT))
    ));
    assert!(send(&mut h, Command::Engage));
    step(&mut h, 1);
    assert!(send(&mut h, Command::PetOrder(crate::pets::Command::Stay)));
    // First consume the independently paid NPC Surge. Otherwise a prepared
    // near-concession owner legitimately heals from his still-living wyvern.
    h.state.practice.as_mut().unwrap().enemy_hp = stars::DRAGOON_TRIAL.hp / 2;
    step(&mut h, 1);
    assert!(h.state.maat.dragoon_surge_used());
    assert!(!h.state.pets.hostile().present());
    h.state.practice.as_mut().unwrap().enemy_hp = stars::DRAGOON_TRIAL.hp / 5 + 1;
    let initial = h.checkpoint();
    let rewards = (
        h.state.career.xp_of(Job::Dragoon),
        h.state.wallet,
        h.state.progression.wins,
    );
    let mut won = false;
    for skipped in 0..128 {
        h.restore(initial.clone()).unwrap();
        for _ in 0..skipped {
            h.state.tactical.skills.percentile();
        }
        assert!(h.state.practice.unwrap().player_swing.is_some());
        assert_eq!(h.state.action_blocker(Action::Strike), Some("Cooldown"));
        step(&mut h, 30);
        if h.state.stars.phase() == Phase::Won {
            won = true;
            break;
        }
    }
    assert!(
        won,
        "A real admitted nativeownerhit mustcross the concession threshold"
    );
    assert!(h.state.stars.won(Job::Dragoon));
    assert!(!h.state.pets.hostile().present());
    assert_eq!(h.state.pets.player().generation(), own);
    assert_eq!(
        (h.state.pets.player().hp(), h.state.pets.player().tp()),
        pools
    );
    assert!(h.state.pets.player().recast(6) > 0);
    assert_eq!(
        (
            h.state.career.xp_of(Job::Dragoon),
            h.state.wallet,
            h.state.progression.wins
        ),
        rewards
    );
    let arena = *world::for_job(Job::Dragoon);
    assert!(h
        .exit_stars_with_withdrawal(arena.lobby, 0., false)
        .unwrap());
    assert_eq!(h.state.pets.player().generation(), own);
    assert!(!h.state.pets.player().placed());
    assert_eq!(
        (h.state.pets.player().hp(), h.state.pets.player().tp()),
        pools
    );
    assert!(h.state.stars.report(&mut h.state.career).unwrap());
    assert_eq!(
        crate::job_content::rules_for(h.state.career)
            .unwrap()
            .level_cap(),
        75
    );
    assert_eq!(h.state.career.xp_of(Job::Dragoon), rewards.0);
}

#[test]
fn dragoon_trial_paid_retry_consumes_new_testimony_without_resummoning_or_refilling_character_pet()
{
    let mut h = maat_host();
    let own = call(&mut h);
    h.state.pets.player_mut().receive_damage(80);
    h.state.pets.player_mut().grant_tp(500);
    h.state.pets.player_mut().pay_clock(6, 400);
    let pools = (h.state.pets.player().hp(), h.state.pets.player().tp());
    assert!(h.admit_stars_trial().unwrap());
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::DRAGOON_MAAT))
    ));
    assert!(send(&mut h, Command::Engage));
    step(&mut h, 1);
    let npc = h.state.pets.hostile().generation();
    let arena = *world::for_job(Job::Dragoon);
    assert!(h.exit_stars_with_withdrawal(arena.lobby, 0., true).unwrap());
    assert!(!h.state.pets.hostile().present());
    assert_eq!(h.state.pets.player().generation(), own);
    assert_eq!(
        (h.state.pets.player().hp(), h.state.pets.player().tp()),
        pools
    );
    assert_eq!(h.state.inventory.count(Item::DragoonTestimony), 0);
    let source = stars::DRAGOON_SOURCE_ROW;
    assert_eq!(
        stars::acquire(
            h.state.stars,
            source.ordinal,
            source.actor,
            source.kind,
            0,
            &mut h.state.inventory,
            Default::default()
        ),
        Some((Item::DragoonTestimony, true))
    );
    assert!(h.state.stars.invite(h.state.career, h.state.inventory));
    assert!(h
        .admit_stars_with_arrival(Some((arena.arrival, 0.)))
        .unwrap());
    assert_eq!(h.state.stars.attempts(), 2);
    assert_eq!(h.state.inventory.count(Item::DragoonTestimony), 0);
    assert_eq!(h.state.pets.player().generation(), own);
    assert_eq!(
        (h.state.pets.player().hp(), h.state.pets.player().tp()),
        pools
    );
    assert!(h.state.pets.player().recast(6) > 0);
    assert!(!h.state.pets.hostile().present());
    approach_maat(&mut h);
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::DRAGOON_MAAT))
    ));
    assert_eq!(h.state.engage_blocker(), None);
    assert!(send(&mut h, Command::Engage));
    assert!(h.state.pets.hostile().generation() > npc);
    assert_eq!(
        h.state.maat.dragoon_pet_generation(),
        Some(h.state.pets.hostile().generation())
    );
    h.state
        .maat
        .validate(Some(Job::Dragoon), h.state.stars.attempts(), true, true)
        .unwrap();
    assert!(h
        .state
        .maat
        .validate(Some(Job::Dragoon), h.state.stars.attempts() - 1, true, true)
        .is_err());
    let admitted = h.state.pets.hostile().generation();
    step(&mut h, 1);
    assert_eq!(h.state.pets.hostile().generation(), admitted);
}

fn approach_maat(h: &mut Authority) {
    for _ in 0..600 {
        let target = h
            .state
            .npcs
            .iter()
            .find(|n| n.id == stars::DRAGOON_MAAT)
            .unwrap()
            .position;
        let delta = target - h.state.player.position;
        if delta.length() <= 2.2 {
            break;
        }
        let direction = delta.xz().normalize();

        send(
            h,
            Command::Input {
                movement: Vec2::new(direction.x, -direction.y),
                yaw: 0.,
            },
        );
        step(h, 1);
    }
    send(
        h,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: h.yaw,
        },
    );
    let target = h
        .state
        .npcs
        .iter()
        .find(|n| n.id == stars::DRAGOON_MAAT)
        .unwrap()
        .position;
    assert!(
        h.state.player.position.distance(target) <= 2.5,
        "Native supported movement must approach Maat from the actual arrival"
    );
}

#[test]
fn dragoon_maat_wyvern_is_once_per_attempt_and_ko_never_awards_its_owner_or_needs_player_sp_book() {
    let mut h = maat_host();
    h.state.special = Default::default();
    assert!(h.admit_stars_trial().unwrap());
    assert_eq!(h.state.maat.job(), Some(Job::Dragoon));
    assert!(!h.state.pets.hostile().present());
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::DRAGOON_MAAT))
    ));
    assert!(send(&mut h, Command::Engage));
    step(&mut h, 1);
    let npc = h.state.pets.hostile();
    assert!(npc.alive() && npc.placed());
    assert_eq!(npc.level(), 66);
    assert_eq!(
        h.state.maat.dragoon_pet_generation(),
        Some(npc.generation())
    );
    let cp = h.checkpoint();
    let mut b = maat_host();
    b.restore(cp.clone()).unwrap();
    step(&mut h, 1);
    step(&mut b, 1);
    assert_eq!(h.checkpoint(), b.checkpoint());
    let before = (h.state.career, h.state.wallet, h.state.progression.wins);
    let owner_hp = h.state.practice.unwrap().enemy_hp;
    h.state.pets.hostile_mut().receive_damage(u16::MAX);
    pet_actions::settle_lifecycle(&mut h.state).unwrap();
    assert!(!h.state.pets.hostile().present());
    assert!(h.state.maat.dragoon_pet_defeated());
    assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    assert!(!h.state.stars.won(Job::Dragoon));
    assert_eq!(
        (h.state.career, h.state.wallet, h.state.progression.wins),
        before
    );
    wyvern_actions::ensure_maat_pet(&mut h.state).unwrap();
    assert!(!h.state.pets.hostile().present());
}

#[test]
fn maat_surge_absorbs_only_actual_wyvern_and_native_tp_with_fixed_arena_cap() {
    let mut h = maat_host();
    assert!(h.admit_stars_trial().unwrap());
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::DRAGOON_MAAT))
    ));
    assert!(send(&mut h, Command::Engage));
    step(&mut h, 1);
    h.state.pets.hostile_mut().receive_damage(50);
    h.state.pets.hostile_mut().grant_tp(650);
    let pet = h.state.pets.hostile();
    h.state.practice.as_mut().unwrap().enemy_hp = stars::DRAGOON_TRIAL.hp / 2;
    let before_hp = h.state.practice.unwrap().enemy_hp;
    let before_tp = enemy_tp::amount(&h.state, crate::pets::Target::Enemy(stars::DRAGOON_MAAT));
    step(&mut h, 1);
    assert!(h.state.maat.dragoon_surge_used());
    assert!(h.state.maat.dragoon_surge_remaining() > 0);
    assert!(!h.state.pets.hostile().present());
    assert_eq!(
        h.state.practice.unwrap().enemy_hp,
        (before_hp + pet.hp()).min(stars::DRAGOON_TRIAL.hp)
    );
    assert_eq!(
        enemy_tp::amount(&h.state, crate::pets::Target::Enemy(stars::DRAGOON_MAAT)),
        before_tp + 650
    );
    let cp = h.checkpoint();
    let mut b = maat_host();
    b.restore(cp.clone()).unwrap();
    step(&mut h, 1);
    step(&mut b, 1);
    assert_eq!(h.checkpoint(), b.checkpoint());
}

#[test]
fn same_scene_trial_transport_keeps_wyvern_growth_and_actual_above_base_hp() {
    let mut h = maat_host();
    call(&mut h);
    h.state.pets.player_mut().award_wyvern_xp(1000);
    h.state.pets.player_mut().heal(u16::MAX);
    h.state.pets.player_mut().receive_damage(20);
    let pet = h.state.pets.player();
    let mut ungrown = pet;
    ungrown.clear_wyvern_growth();
    assert!(
        pet.hp() > ungrown.caps().hp,
        "Grown level66 HP exceeds its ungrown cap"
    );
    let arena = *world::for_job(Job::Dragoon);
    assert!(h
        .admit_stars_with_arrival(Some((arena.arrival, arena.heading)))
        .unwrap());
    assert_eq!(h.state.pets.player().wyvern_xp(), 1000);
    assert_eq!(h.state.pets.player().hp(), pet.hp());
    assert_eq!(h.state.pets.player().generation(), pet.generation());
    assert!(!h.state.pets.player().placed());
    assert!(h.state.dragoon.recast(Ability::CallWyvern) > 0);
}

#[test]
fn queued_breath_heel_cancels_actual_prepaid_reservation_without_restoring_tp_or_triggering_later()
{
    use crate::weapon_skills::Id;
    let mut h = fixture();
    polearm_ws(&mut h);
    call(&mut h);
    h.state.pets.player_mut().grant_tp(800);
    assert!(send(&mut h, Command::UseWeaponSkill(Id::DoubleThrust)));
    assert!(h.state.dragoon.payment().is_some());
    assert_eq!(h.state.pets.player().tp(), 0);
    let recovery = h.state.pets.player().recovery();
    assert!(send(&mut h, Command::PetOrder(crate::pets::Command::Stay)));
    assert!(h.state.dragoon.payment().is_none());
    assert_eq!(h.state.pets.player().tp(), 0);
    assert_eq!(h.state.pets.player().recovery(), recovery);
    let cp = h.checkpoint();
    let mut b = fixture();
    b.restore(cp.clone()).unwrap();
    step(&mut h, 400);
    step(&mut b, 400);
    assert_eq!(h.checkpoint(), b.checkpoint());
    assert!(!h
        .state
        .battle
        .entries()
        .iter()
        .any(|e| matches!(e.kind, crate::battle::Kind::WyvernBreath { .. })));
}

#[test]
fn real_surge_high_jump_pays_clock_and_reduces_only_actual_canonical_target_tp_proportionate_to_damage(
) {
    use crate::pets::Target;
    let mut h = fixture();
    call(&mut h);
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    h.state.player = Player::new(control_position(&h.state, enemy).unwrap() + Vec3::Z * 2.);
    h.state.selected_target = Some(enemy);
    assert!(send(
        &mut h,
        Command::UseDragoonAbility(Ability::SpiritSurge)
    ));
    enemy_tp::add(&mut h.state, Target::Enemy(enemy), 2000).unwrap();
    let cp = h.checkpoint();
    let mut positive = false;
    for skip in 0..64 {
        h.restore(cp.clone()).unwrap();
        h.state.selected_target = Some(enemy);
        for _ in 0..skip {
            h.state.tactical.skills.percentile();
        }
        let before = h.state.practice.unwrap().enemy_hp;
        let cap = h.state.practice.unwrap().max_hp();
        assert!(send(&mut h, Command::UseDragoonAbility(Ability::HighJump)));
        let actual = before - h.state.practice.unwrap().enemy_hp;
        assert_eq!(h.state.dragoon.recast(Ability::HighJump), 180 * 60);
        if actual > 0 {
            let drain = (2000u32 * u32::from(actual) / u32::from(cap)).min(2000) as u16;
            assert_eq!(
                enemy_tp::amount(&h.state, Target::Enemy(enemy)),
                2100 - drain
            );
            assert!(h.state.tactical.amount() > 0);
            positive = true;
            break;
        }
    }
    assert!(
        positive,
        "A legal source-bound HighJump must produce a positive physical hit"
    );
}

fn queued_native_impact(h: &mut Authority) {
    // Prepare the saved Round through its ordinary scheduling API. No private
    // counter edit, fake recipient, damage or payment is introduced.
    let mut round = h.state.practice.unwrap();
    // Finish any earlier master windup out of contact. Enemy recovery only
    // counts down while incoming_reachable, so the new admission below must
    // supply true and stop before elapsed15 (the first actual damage frame).
    for _ in 0..30 {
        if round.player_swing.is_none() {
            break;
        }
        round.tick_events_with_actor_targets(
            false,
            false,
            false,
            crate::campaign_timing::enemy_recovery(h.state.career),
            true,
        );
    }
    for _ in 0..2000 {
        if round.enemy_swing == Some(14) && round.player_swing.is_none() {
            break;
        }
        round.tick_events_with_actor_targets(
            false,
            true,
            false,
            crate::campaign_timing::enemy_recovery(h.state.career),
            true,
        );
    }
    assert_eq!(round.enemy_swing, Some(14));
    assert!(round.player_swing.is_none());
    round.validate_career(h.state.career).unwrap();
    h.state.practice = Some(round);
    h.state.auto_attack = None;
}

#[test]
fn native_queued_impacts_respect_super_jump_and_solo_maat_suspends_support_counter() {
    for protected_owner in [false, true] {
        let mut h = if protected_owner {
            let mut host = maat_host();
            let earned = fixture();
            host.state.career = earned.state.career;
            host.state.stars = earned.state.stars;
            host.state.party_battle.reconcile_level(host.state.career);
            earned_support(&mut host, Job::Monk);
            assert!(host
                .state
                .stars
                .invite(host.state.career, host.state.inventory));
            assert!(host.admit_stars_trial().unwrap());
            assert!(send(
                &mut host,
                Command::SelectTarget(Some(stars::DRAGOON_MAAT))
            ));
            assert!(send(&mut host, Command::Engage));
            for _ in 0..1200 {
                if host.state.maat.dragoon_airborne() > 0 {
                    break;
                }
                step(&mut host, 1);
            }
            assert!(
                host.state.maat.dragoon_airborne() > 0,
                "actual NPC controller must admit SuperJump"
            );
            host
        } else {
            let mut host = fixture();
            earned_support(&mut host, Job::Monk);
            host
        };
        let counter = crate::job_traits::chance(h.state.career, crate::job_traits::Trait::Counter);
        if protected_owner {
            assert_eq!(
                counter, 0,
                "Solo Maat suspends the legitimately earned Monk support"
            );
        } else {
            assert!(
                counter > 0,
                "Ordinary Dragoon/Monk must have an actual Counter chance"
            );
        }
        h.state
            .party_battle
            .traits
            .adopt(h.state.career, true)
            .unwrap();
        let enemy = h.state.practice.unwrap().opponent.npc_id();
        if !protected_owner {
            h.state.player = Player::new(control_position(&h.state, enemy).unwrap() + Vec3::Z * 2.);
            h.state.selected_target = Some(enemy);
        }
        queued_native_impact(&mut h);
        if !protected_owner {
            assert!(send(&mut h, Command::UseDragoonAbility(Ability::SuperJump)));
        }
        let hp = h.state.practice.unwrap().enemy_hp;
        let rng = h.state.tactical.skills;
        let feed = h.state.battle.entries().len();
        step(&mut h, 1);
        assert_eq!(
            h.state.practice.unwrap().enemy_hp,
            hp,
            "No Counter or native extra can hit while either side is protected"
        );
        assert_eq!(
            h.state.tactical.skills, rng,
            "No contact must not draw Counter/extra-attack RNG"
        );
        assert!(
            !h.state.battle.entries().iter().skip(feed).any(|e| matches!(
                e.kind,
                crate::battle::Kind::Hit {
                    outgoing: true,
                    amount: 1..,
                    ..
                }
            ))
        );
    }
}

fn ordinary_growth_host() -> Authority {
    let original = fixture();
    let source = stars::Source {
        job: Job::WhiteMage,
        ordinal: 151,
        actor: 0x0109719f,
        kind: stars::Acquisition::Kill,
        chance: 5,
    };
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|row| row.area == source.ordinal)
        .unwrap()
        .scene;
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: source.ordinal,
                entity_slot: 6882,
                entity_source: 1,
                area_source: 1,
            },
            vec![Actor {
                id: source.actor,
                source_row: 191,
                name: "Yagudo High Priest".into(),
                home: Vec3::new(0., 0., 2.),
                role: Role::Hostile,
                radius: 0.3,
                height: 1.8,
            }],
            Vec3::ZERO,
        )
        .unwrap(),
    );
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        Vec2::ZERO,
        scene,
        area.clone(),
    )
    .unwrap()
    .with_character_storage()
    .unwrap()
    .with_clouds_content(true)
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
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_defense_content(true)
    .unwrap()
    .with_ranged_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap();
    h = h.with_party_ability_content(true).unwrap();
    let mut cp = original.checkpoint();
    cp.position = Vec3::ZERO;
    cp.motion = Default::default();
    cp.area_identity = area.identity();
    cp.area_combat = crate::area_combat::Population::new(&area);
    {
        let cp = cp.data_mut();
        cp.area_motion = crate::area_motion::Motion::from_population(&area, &cp.area_combat, None);
    }
    // This legal ordinary Dragoon has not adopted Steal. Its optional claims
    // must remain default; constructing Claims::new without the book was the
    // original fixture error, not a reward-path prerequisite.
    cp.steal = Default::default();
    cp.steal_claims = Default::default();
    cp.practice = None;
    cp.battle_group = Default::default();
    cp.party_battle.arrive();
    cp.field_magic.arrive();
    h.restore(cp.clone()).unwrap();
    h
}

#[test]
fn actual_level75_ordinary_merit_diverted_award_grows_once_but_scout_and_rival_training_never_grow()
{
    use crate::practice::{Opponent, Outcome, Round};
    let mut h = ordinary_growth_host();
    assert!(!h.state.steal.enabled());
    call(&mut h);
    let hp = h.state.pets.player().hp();
    let generation = h.state.pets.player().generation();
    let actor = 0x0109719f;
    let mut ordinary =
        Round::for_career(Opponent::Area(actor), h.state.health.hp, h.state.career).unwrap();
    let reward = ordinary.reward();
    assert!(
        reward > 0,
        "Use an actual level72 ordinary enemy that still rewards a level75 character"
    );
    let career_xp = h.state.career.xp_of(Job::Dragoon);
    let merit = h.state.merits;
    ordinary.enemy_hp = 0;
    ordinary.finish(Outcome::Won);
    h.state.practice = Some(ordinary);
    award_victory(&mut h.state).unwrap();
    assert_eq!(h.state.steal_claims, crate::steal::Claims::default());
    assert_eq!(
        h.state.career.xp_of(Job::Dragoon),
        career_xp,
        "Level75 EXP is diverted instead of raising the capped career total"
    );
    assert_ne!(
        h.state.merits, merit,
        "The ordinary reward reaches the real earned-merit transaction"
    );
    assert_eq!(h.state.pets.player().wyvern_xp(), reward.min(1000) as u16);
    assert_eq!(h.state.pets.player().generation(), generation);
    assert_eq!(
        h.state.pets.player().hp(),
        hp,
        "Growth raises a maximum without healing current HP"
    );
    let recorded = (
        h.state.pets.player().wyvern_xp(),
        h.state.progression.wins,
        h.state.merits,
    );
    step(&mut h, 1);
    let awarded = h.checkpoint();
    let mut continued = ordinary_growth_host();
    continued.restore(awarded.clone()).unwrap();
    assert_eq!(continued.state.pets.player(), h.state.pets.player());
    assert_eq!(
        (
            h.state.pets.player().wyvern_xp(),
            h.state.progression.wins,
            h.state.merits
        ),
        recorded,
        "An already terminal native round is not rewarded again by advancement"
    );
    for opponent in [Opponent::Scout, Opponent::Rival] {
        // Legacy training still enters this shared reward boundary. Its
        // explicit opponent tag cannot acquire ordinary encounter provenance.
        h.state.pets.player_mut().clear_wyvern_growth();
        let mut training = Round::for_opponent(opponent, h.state.health.hp);
        assert!(training.reward() > 0);
        training.enemy_hp = 0;
        training.finish(Outcome::Won);
        h.state.practice = Some(training);
        award_victory(&mut h.state).unwrap();
        assert_eq!(
            h.state.pets.player().wyvern_xp(),
            0,
            "Training must not credit wyvern growth"
        );
        assert_eq!(h.state.pets.player().generation(), generation);
    }
}
