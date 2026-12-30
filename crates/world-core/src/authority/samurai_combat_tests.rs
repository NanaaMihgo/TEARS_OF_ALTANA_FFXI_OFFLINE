//! Actual Samurai commands share the earned/source-valid Great Katana fixture.
use super::samurai_weapon_skill_tests::{fixture, ready as ws_ready, send, step, train};
use super::*;
use crate::{
    battle::{Kind, Source},
    inventory::Item,
    melee_skills::Skill,
    party::Member,
    practice::Opponent,
    samurai::Ability,
    samurai_rewards::Merit,
    weapon_skills::Id,
};
const TARGET: u32 = physical_authority_tests::ENEMY;
fn amount(h: &Authority, source: Source, outgoing: bool) -> u16 {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|entry| match entry.kind {
            Kind::Hit {
                opponent: Opponent::Area(id),
                source: s,
                outgoing: o,
                amount,
                ..
            } if id == TARGET && s == source && o == outgoing => Some(amount),
            _ => None,
        })
        .sum()
}
fn set_tp(h: &mut Authority, tp: u16) {
    h.state.tactical.clear();
    h.state.tactical.weapon_skill_return(tp);
}
fn ready() -> Authority {
    let mut h = fixture();
    train(&mut h, 5);
    ws_ready(&mut h);
    h
}
fn positive_ws(h: &mut Authority, id: Id, cost: u16, effective_tp: u16) {
    let mut saved = h.checkpoint();
    for _ in 0..256 {
        h.restore(saved.clone()).unwrap();
        assert!(send(h, Command::SelectTarget(Some(TARGET))));
        h.state.battle = Default::default();
        assert_eq!(
            h.state
                .samurai
                .weapon_skill_payment(h.state.tactical.amount())
                .unwrap()
                .cost,
            cost
        );
        assert!(send(h, Command::UseWeaponSkill(id)));
        if amount(h, Source::WeaponSkill(id), true) > 0 {
            assert!(h.state.battle.entries().iter().any(|entry|matches!(entry.kind,Kind::SamuraiWeaponSkill{id:s,cost:c,effective_tp:t} if s==id&&c==cost&&t==effective_tp)));
            return;
        }
        saved.tactical.skills.roll(100);
    }
    panic!("saved stream did not produce a real positive Samurai WS");
}
#[test]
fn samurai_real_meikyo_spends_three_thousand_in_three_paid_effective_tp_steps() {
    let mut h = ready();
    set_tp(&mut h, 0);
    assert!(send(
        &mut h,
        Command::UseSamuraiAbility(Ability::MeikyoShisui)
    ));
    assert_eq!(h.state.tactical.amount(), 3000);
    let paid = h.state.samurai.recast(Ability::MeikyoShisui);
    assert!(paid > 0);
    for effective in [3000, 2000, 1000] {
        ws_ready(&mut h);
        assert_eq!(h.state.tactical.amount(), effective);
        positive_ws(&mut h, Id::GreatKatanaInitiate, 1000, effective);
        assert_eq!(
            h.state.tactical.amount(),
            effective - 1000,
            "landed WS cannot return TP during Meikyo"
        );
    }
    let before = h.checkpoint();
    assert!(!send(
        &mut h,
        Command::UseWeaponSkill(Id::GreatKatanaInitiate)
    ));
    assert_eq!(h.checkpoint(), before);
    assert!(!send(
        &mut h,
        Command::UseSamuraiAbility(Ability::MeikyoShisui)
    ));
    assert_eq!(h.state.tactical.amount(), 0);
    assert!(h.state.samurai.recast(Ability::MeikyoShisui) > 0);
}
#[test]
fn samurai_real_meikyo_suppresses_normal_and_incoming_tp_but_meditate_grants_five_pulses() {
    let mut h = ready();
    set_tp(&mut h, 0);
    assert!(send(
        &mut h,
        Command::UseSamuraiAbility(Ability::MeikyoShisui)
    ));
    positive_ws(&mut h, Id::GreatKatanaInitiate, 1000, 3000);
    assert_eq!(h.state.tactical.amount(), 2000);
    ws_ready(&mut h);
    assert!(send(&mut h, Command::Engage));
    step(&mut h, 1);
    let round = h.state.practice.as_mut().unwrap();
    assert!(round.player_swing.is_some());
    round.player_swing = Some(14);
    round.cooldown = round.cycle_ticks - 14;
    let mut saved = h.checkpoint();
    let mut landed = false;
    for _ in 0..256 {
        h.restore(saved.clone()).unwrap();
        h.state.auto_attack = Some(Opponent::Area(TARGET));
        h.state.battle = Default::default();
        step(&mut h, 1);
        if amount(&h, Source::Strike, true) > 0 {
            landed = true;
            break;
        }
        saved.tactical.skills.roll(100);
    }
    assert!(landed);
    assert_eq!(
        h.state.tactical.amount(),
        2000,
        "real ordinary hit cannot return Meikyo TP"
    );
    // Continue suspends the player's autoattack; wake the actual surviving
    // source and let its real counter/windup reach the pre-impact frame.
    let cp = h.checkpoint();
    h.restore(cp.clone()).unwrap();
    h.state.battle_group.controls.hurt(TARGET, true, true);
    for _ in 0..600 {
        if h.state.practice.is_some_and(|r| r.enemy_swing == Some(14)) {
            break;
        }
        step(&mut h, 1);
    }
    assert_eq!(h.state.practice.unwrap().enemy_swing, Some(14));
    let hp = h.state.health.hp;
    let mut saved = h.checkpoint();
    let mut landed = false;
    for _ in 0..256 {
        h.restore(saved.clone()).unwrap();
        h.state.battle = Default::default();
        step(&mut h, 1);
        let actual = amount(&h, Source::Strike, false);
        if actual > 0 {
            assert_eq!(hp - h.state.health.hp, actual);
            landed = true;
            break;
        }
        saved.tactical.skills.roll(100);
    }
    assert!(landed);
    assert_eq!(
        h.state.tactical.amount(),
        2000,
        "real incoming hit cannot return Meikyo TP"
    );
    // Meditate is an explicit finite grant and remains operative during Meikyo.
    set_tp(&mut h, 0);
    assert!(send(&mut h, Command::UseSamuraiAbility(Ability::Meditate)));
    for pulse in 1..=5 {
        step(&mut h, 180);
        assert_eq!(h.state.tactical.amount(), pulse * 200);
    }
    step(&mut h, 180);
    assert_eq!(h.state.tactical.amount(), 1000);
    assert!(!send(&mut h, Command::UseSamuraiAbility(Ability::Meditate)));
}
#[test]
fn samurai_sekkanoki_pays_one_thousand_at_effective_one_thousand_and_cancel_never_refunds() {
    let mut h = ready();
    for _ in 0..32768 {
        if h.state
            .tactical
            .skills
            .effective(h.state.career, Skill::Archery)
            >= 5
        {
            break;
        }
        h.state
            .tactical
            .skills
            .train(h.state.career, Skill::Archery, 75);
    }
    let bow = Item::decode(17152).unwrap();
    let arrow = Item::decode(17330).unwrap();
    assert!(h.state.inventory.add(bow, 1));
    assert!(h.state.inventory.add(arrow, 1));
    assert!(send(
        &mut h,
        Command::EquipSlot {
            slot: crate::loadout::Slot::Range,
            item: Some(bow)
        }
    ));
    assert!(send(
        &mut h,
        Command::EquipSlot {
            slot: crate::loadout::Slot::Ammo,
            item: Some(arrow)
        }
    ));
    set_tp(&mut h, 2500);
    assert!(send(&mut h, Command::UseSamuraiAbility(Ability::Sekkanoki)));
    assert!(send(&mut h, Command::UseWeaponSkill(Id::BowInitiate)));
    assert_eq!(h.state.tactical.amount(), 1500);
    assert_eq!(
        h.state.ranged_weapon_skill.pending(),
        Some((Id::BowInitiate, 1000))
    );
    assert!(!h.state.samurai.active(Ability::Sekkanoki));
    assert_eq!(h.state.inventory.count(arrow), 0);
    let saved = h.checkpoint();
    let mut continued = fixture();
    continued.restore(saved.clone()).unwrap();
    assert_eq!(continued.checkpoint(), saved);
    assert!(send(&mut continued, Command::CancelRanged));
    assert_eq!(continued.state.tactical.amount(), 1500);
    assert_eq!(continued.state.inventory.count(arrow), 0);
    assert!(!continued.state.samurai.active(Ability::Sekkanoki));
    assert!(!send(
        &mut continued,
        Command::UseSamuraiAbility(Ability::Sekkanoki)
    ));
    for _ in 0..120 {
        if !continued.state.projectile.busy() {
            break;
        }
        step(&mut continued, 1);
    }
    ws_ready(&mut continued);
    positive_ws(&mut continued, Id::GreatKatanaInitiate, 1500, 1500);
    assert!(
        continued.state.tactical.amount() < 1000,
        "the next ordinary WS spends all remaining TP"
    );
}
#[test]
fn samurai_real_stances_require_a_two_handed_weapon_and_preserve_magic_phase_and_paid_grace() {
    for weapon in [Item::TerminalCesti, Item::TerminalSword] {
        let mut h = fixture();
        assert!(h.state.inventory.add(weapon, 1));
        assert!(send(&mut h, Command::EquipWeapon(Some(weapon))));
        let before = h.checkpoint();
        assert!(!send(&mut h, Command::UseSamuraiAbility(Ability::Hasso)));
        assert_eq!(h.checkpoint(), before);
        assert!(!send(&mut h, Command::UseSamuraiAbility(Ability::Seigan)));
        assert_eq!(h.checkpoint(), before);
    }
    let mut h = ready();
    let base = h.state.attack_cycle();
    let tp = h.state.tactical.amount();
    assert!(send(&mut h, Command::UseSamuraiAbility(Ability::Hasso)));
    assert!(h.state.attack_cycle() < base);
    assert_eq!(h.state.tactical.amount(), tp);
    assert!(send(&mut h, Command::Engage));
    step(&mut h, 1);
    assert!(h.state.practice.unwrap().player_swing.is_some());
    // A stance does not wait for the swing, and a save made then opens.
    let mut mid = h.clone();
    assert!(send(&mut mid, Command::UseSamuraiAbility(Ability::Seigan)));
    assert!(mid.state.samurai.active(Ability::Seigan));
    fixture().restore(mid.checkpoint()).unwrap();
    step(&mut mid, 60);
    fixture().restore(mid.checkpoint()).unwrap();
    ws_ready(&mut h);
    assert!(send(&mut h, Command::UseSamuraiAbility(Ability::Seigan)));
    assert!(!h.state.samurai.active(Ability::Hasso));
    assert!(h.state.samurai.active(Ability::Seigan));
    assert!(h.state.samurai.hasso_pending_proof());
    let saved = h.checkpoint();
    let mut continued = fixture();
    continued.restore(saved.clone()).unwrap();
    assert_eq!(continued.checkpoint(), saved);
    let phase = continued.state.samurai.encode()[107];
    let remaining = continued.state.samurai.remaining(Ability::Seigan);
    let clock = continued.state.clock.ticks();
    for tick in 1..=30 {
        step(&mut continued, 1);
        assert_eq!(continued.state.samurai.encode()[107], (phase + tick) % 3);
    }
    assert_eq!(continued.state.clock.ticks(), clock + 30);
    assert_eq!(
        continued.state.samurai.remaining(Ability::Seigan),
        remaining - 30
    );
    assert!(!continued.state.samurai.hasso_pending_proof());
    assert!(continued.state.samurai.recast(Ability::Hasso) > 0);
    continued.restore(continued.checkpoint()).unwrap();
}
#[test]
fn samurai_shikikoyo_transfers_only_surplus_into_real_selected_ally_capacity_and_continue_cannot_repeat(
) {
    for initial in [0, 2500] {
        let mut h = fixture();
        let member = Member::SanDoriaHealer;
        h.state.merits.earn(10000);
        h.state
            .samurai_rewards
            .spend(h.state.career, &mut h.state.merits, Merit::Shikikoyo)
            .unwrap();
        assert!(h.state.career.invite_companion(member).unwrap());
        assert!(!h.state.party_battle.actor(member).placed);
        assert!(!send(&mut h, Command::SelectSamuraiAlly(Some(member))));
        for _ in 0..30 {
            if h.state.party_battle.actor(member).placed {
                break;
            }
            step(&mut h, 1);
        }
        assert!(h.state.party_battle.actor(member).placed);
        assert!(h.state.party_battle.actor(member).hp > 0);
        assert_eq!(h.state.party_battle.grant_tp(member, initial), initial);
        set_tp(&mut h, 2500);
        let before = h.checkpoint();
        assert!(!send(
            &mut h,
            Command::UseSamuraiAbility(Ability::Shikikoyo)
        ));
        assert_eq!(h.checkpoint(), before, "no target cannot grant TP to self");
        assert!(send(&mut h, Command::SelectSamuraiAlly(Some(member))));
        let transfer = (3000 - initial).min(1500);
        assert!(send(&mut h, Command::UseSamuraiAbility(Ability::Shikikoyo)));
        assert_eq!(h.state.tactical.amount(), 2500 - transfer);
        assert!(h.state.tactical.amount() >= 1000);
        assert_eq!(h.state.party_battle.actor(member).tp, initial + transfer);
        assert!(h.state.battle.entries().iter().any(|entry|matches!(entry.kind,Kind::SamuraiAbility{ability:Ability::Shikikoyo,tp,ally:Some(m)} if tp==transfer&&m==member)));
        let paid = h.checkpoint();
        let mut continued = fixture();
        continued.restore(paid.clone()).unwrap();
        assert_eq!(continued.checkpoint(), paid);
        assert!(!send(
            &mut continued,
            Command::UseSamuraiAbility(Ability::Shikikoyo)
        ));
        assert_eq!(continued.checkpoint(), paid);
    }
}
