//! Incoming recipient boundaries and real registered spell timing for Samurai.
use super::samurai_weapon_skill_tests::{configured, fixture, send, step};
use super::*;
use crate::{
    battle::{Kind, Source},
    jobs::{ChangeContext, Job},
    practice::{Outcome, Round},
    samurai::Ability,
    spellbook::{Scroll, Spell},
};

fn floor() -> CollisionWorld {
    CollisionWorld::new([
        [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
        [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
    ])
}
fn due(r: Round, c: crate::jobs::Career, hp: u16, attacking: bool) -> Round {
    let mut r = r;
    r.sync_character(c, hp).unwrap();
    let mut b = Round::encode_saved(Some(r));
    b[10..12].copy_from_slice(&(if attacking { 14u16 } else { u16::MAX }).to_le_bytes());
    b[14..16].copy_from_slice(
        &(if attacking {
            0u16
        } else {
            crate::campaign_timing::enemy_recovery(c)
        })
        .to_le_bytes(),
    );
    Round::decode_saved_with_definition(
        &b,
        crate::resources::caps(c).hp,
        c.weapon_timing_enabled(),
        c.hand_to_hand_enabled(),
        true,
        r.enemy_reference(),
    )
    .unwrap()
    .unwrap()
}
pub(super) fn group_fixture() -> (Authority, u32) {
    // Reuse the canonical admitted Journey formation, not an invented group
    // reference. The character retains the genuine earned Samurai75 proof.
    let source = additional_recovery_tests::banishga_group_fixture(Spell::Banishga);
    let group = source.checkpoint();
    let area = source.state.area.as_ref().unwrap().clone();
    let mut h = configured(floor(), area.clone());
    let mut cp = fixture().checkpoint();
    cp.area_identity = group.area_identity;
    cp.area_combat = group.area_combat;
    cp.area_motion = group.area_motion;
    cp.practice = group.practice;
    cp.battle_group = group.battle_group;
    cp.nation_mission = group.nation_mission;
    cp.battle_magic = group.battle_magic;
    cp.position = Vec3::new(1.5, 0., 0.);
    cp.enmity.clear();
    {
        let cp = cp.data_mut();
        cp.battle_group
            .synchronize(cp.practice.as_mut().unwrap(), cp.career, cp.health.hp)
            .unwrap();
    }
    cp.practice = Some(due(cp.practice.unwrap(), cp.career, cp.health.hp, false));
    let secondary = cp
        .battle_group
        .rounds(cp.practice)
        .into_iter()
        .flatten()
        .find(|r| r.opponent != cp.practice.unwrap().opponent)
        .unwrap();
    let id = secondary.opponent.npc_id();
    {
        let cp = cp.data_mut();
        cp.battle_group
            .update_enemy(due(secondary, cp.career, cp.health.hp, true));
    }
    h.restore(cp.clone()).unwrap();
    (h, id)
}
#[test]
fn samurai_third_eye_anticipates_a_real_secondary_melee_hit() {
    let (mut h, target) = group_fixture();
    let mut candidate = h.checkpoint();
    let hp = h.state.health.hp;
    let mut landed = None;
    for _ in 0..512 {
        h.restore(candidate.clone()).unwrap();
        h.state.battle = Default::default();
        step(&mut h, 1);
        if h.state.battle.entries().iter().any(|e| {
            matches!(e.kind,
            Kind::Hit{opponent,outgoing:false,amount,source:Source::Strike,..}
            if opponent.npc_id()==target && amount>0)
        }) {
            landed = Some(candidate);
            assert!(h.state.health.hp < hp);
            break;
        }
        candidate.tactical.skills.roll(100);
    }
    h.restore(landed.expect("find a real resolved secondary hit"))
        .unwrap();
    assert!(send(&mut h, Command::UseSamuraiAbility(Ability::ThirdEye)));
    h.state.battle = Default::default();
    step(&mut h, 1);
    assert!(h.state.battle.entries().iter().any(|e| matches!(e.kind,
        Kind::ThirdEye{opponent,counter:false,..} if opponent.npc_id()==target)));
    assert_eq!(h.state.health.hp, hp);
    assert!(!h.state.samurai.active(Ability::ThirdEye));
}
#[test]
fn samurai_third_eye_is_not_spent_by_actual_incoming_ranged_damage() {
    let mut h = fixture();
    assert!(send(&mut h, Command::UseSamuraiAbility(Ability::ThirdEye)));
    let remaining = h.state.samurai.remaining(Ability::ThirdEye);
    let mut candidate = h.checkpoint();
    let hp = h.state.health.hp;
    let mut hit = false;
    for _ in 0..256 {
        h.restore(candidate.clone()).unwrap();
        h.state.battle = Default::default();
        // This isolates the real incoming ranged defense/HP consumer. The
        // Ranger controller's admission and paid Continue are tested separately.
        let round = h.state.practice.unwrap();
        maat_ranged_impact(&mut h.state, round, false);
        if h.state.health.hp < hp {
            hit = true;
            assert!(h.state.battle.entries().iter().any(|e| matches!(e.kind,
                Kind::Hit{outgoing:false,amount,source:Source::Ranged,..} if amount>0)));
            assert_eq!(h.state.samurai.remaining(Ability::ThirdEye), remaining);
            assert!(!h
                .state
                .battle
                .entries()
                .iter()
                .any(|e| matches!(e.kind, Kind::ThirdEye { .. })));
            break;
        }
        candidate.tactical.skills.roll(100);
    }
    assert!(hit);
}
pub(super) fn caster_fixture() -> Authority {
    let mut h = fixture();
    if let Some(r) = h.state.practice.as_mut() {
        r.finish(Outcome::Stopped);
    }
    h.state.area_combat.resolve(h.state.practice);
    h.state.practice = None;
    h.state.enmity.clear();
    h.state.auto_attack = None;
    h.state.battle_group = Default::default();
    h.state.selected_target = None;
    let area = h.state.area.as_ref().unwrap();
    h.state.area_motion =
        crate::area_motion::Motion::from_population(area, &h.state.area_combat, None);
    let ctx = ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    assert!(send(&mut h, Command::EquipWeapon(None)));
    let weapon = crate::inventory::Item::InitiateGreatKatana;
    // Earn the support caster's own EXP, consume the actual scroll on its main
    // job, and complete Elder Memories before selecting it as support.
    h.state.career = physical_authority_tests::ranged_career(h.state.career, Job::WhiteMage, 37);
    h.state.party_battle.reconcile_level(h.state.career);
    h.state.health.hp = crate::resources::caps(h.state.career).hp;
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    if !h
        .state
        .career
        .knows(crate::jobs::SpellId::new(Spell::Cure as u16).unwrap())
    {
        assert!(h.state.inventory.add(Scroll::Cure.item(), 1));
        assert!(send(&mut h, Command::LearnRealScroll(Scroll::Cure)));
    }
    if !h.state.career.support().ready() {
        h.state.career.accept_elder_memories().unwrap();
        for item in crate::support_job::ITEMS {
            assert!(h.state.inventory.add(item, 1));
            assert_eq!(
                h.state.career.trade_elder_memories(&mut h.state.inventory),
                Some(item)
            );
        }
        h.state.career.observe_support_zone();
    }
    h.state
        .career
        .change_main(
            Job::Samurai,
            ctx,
            crate::job_content::rules_for(h.state.career).unwrap(),
        )
        .unwrap();
    assert!(h
        .state
        .career
        .select_support(Some(Job::WhiteMage), ctx)
        .unwrap());
    h.state.party_battle.reconcile_level(h.state.career);
    h.state.health.hp = h.state.resource_caps().hp;
    h.state.magic.mana = h.state.resource_caps().mp;
    assert!(h.state.inventory.equip(Some(weapon), h.state.career));
    h.restore(h.checkpoint()).unwrap();
    h
}
#[test]
fn samurai_stance_slows_a_paid_registered_cast_and_recast_but_not_world_time() {
    let mut normal = caster_fixture();
    let mut stance = caster_fixture();
    let mut unequipped = caster_fixture();
    assert!(send(
        &mut stance,
        Command::UseSamuraiAbility(Ability::Hasso)
    ));
    assert!(send(
        &mut unequipped,
        Command::UseSamuraiAbility(Ability::Hasso)
    ));
    assert!(send(&mut unequipped, Command::EquipWeapon(None)));
    let duration = stance.state.samurai.remaining(Ability::Hasso);
    let mp = stance.state.magic.mana;
    for h in [&mut normal, &mut stance, &mut unequipped] {
        assert_eq!(hurt_player(&mut h.state, 100), 100);
        assert!(
            send(h, Command::CastReal(Spell::Cure)),
            "{:?}",
            h.state.real_spell_blocker(Spell::Cure)
        );
    }
    assert_eq!(stance.state.magic.mana, mp - Spell::Cure.definition().mp);
    step(&mut normal, 30);
    step(&mut stance, 30);
    step(&mut unequipped, 30);
    let ordinary = normal.state.real_magic.cast().unwrap();
    assert_eq!(ordinary.elapsed, 30);
    assert_eq!(
        unequipped.state.real_magic.cast().unwrap().elapsed,
        ordinary.elapsed
    );
    assert_eq!(stance.state.real_magic.cast().unwrap().elapsed, 20);
    assert!(
        stance.state.real_magic.remaining(Spell::Cure)
            > normal.state.real_magic.remaining(Spell::Cure)
    );
    assert_eq!(
        stance.state.samurai.remaining(Ability::Hasso),
        duration - 30
    );
    let mut continued = caster_fixture();
    continued.restore(stance.checkpoint()).unwrap();
    for _ in 0..240 {
        step(&mut stance, 1);
        step(&mut continued, 1);
        assert_eq!(stance.checkpoint(), continued.checkpoint());
        if stance.state.real_magic.cast().is_none() {
            break;
        }
    }
    assert!(stance.state.real_magic.cast().is_none());
    assert_eq!(stance.state.magic.mana, mp - Spell::Cure.definition().mp);
}
