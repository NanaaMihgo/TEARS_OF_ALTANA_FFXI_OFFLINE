//! What monsters' TP moves put on the player (`super::ailment_actions`).
use super::*;
use crate::additional_magic::RecoveryEffect;
use crate::monster_skills::{Effect, Holder, Status};

fn afflicted(status: Status, seconds: u16, power: u16) -> Authority {
    let mut h = gear_tests::bare(crate::jobs::Job::Warrior);
    inflict(&mut h, 0, status, seconds, power);
    assert!(h.state.friendly_status_ids(0).contains(&status.id()));
    h
}
fn inflict(h: &mut Authority, actor: u8, status: Status, seconds: u16, power: u16) {
    let s = h.state.as_mut();
    monster_skill_actions::inflict(s, actor, Effect::Status(status), seconds * 60, power);
}
fn run(h: &mut Authority, ticks: u32) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
fn told(h: &Authority, of: Status, gained: bool) -> bool {
    h.state.battle.entries().iter().any(|e| {
        matches!(e.kind, crate::battle::Kind::MonsterStatus {
            holder: Holder::Friendly(0), status, gained: g,
        } if status == of && g == gained)
    })
}
fn send(h: &mut Authority, command: Command) -> bool {
    let r = Request {
        sequence: h.next_sequence(),
        command,
    };
    h.receive(&r.encode().unwrap()).unwrap()
}

#[test]
fn curse_and_max_hp_down_lower_the_maximum_and_run_out() {
    for status in [Status::Curse, Status::MaxHpDown] {
        let mut h = gear_tests::bare(crate::jobs::Job::Warrior);
        let full = h.state.resource_caps().hp;
        h.state.as_mut().health.hp = full;
        inflict(&mut h, 0, status, 2, 50);
        assert_eq!(h.state.resource_caps().hp, (full / 2).max(1), "{status:?}");
        assert_eq!(h.state.health.hp, h.state.resource_caps().hp);
        assert!(told(&h, status, true));
        run(&mut h, 125);
        assert_eq!(h.state.resource_caps().hp, full);
        assert!(told(&h, status, false));
    }
}

#[test]
fn slow_and_weight_lengthen_the_swing_and_shorten_the_stride() {
    let mut h = gear_tests::bare(crate::jobs::Job::Warrior);
    assert_eq!(h.state.ailment_delay(0, 200), 200);
    let pace = h.state.player_pace();
    inflict(&mut h, 0, Status::Slow, 30, 25);
    inflict(&mut h, 0, Status::Weight, 30, 40);
    assert_eq!(h.state.ailment_delay(0, 200), 250);
    assert!((h.state.player_pace() - pace * 0.6).abs() < 0.001);
    // Erase takes one at a time.
    let s = h.state.as_mut();
    assert!(s.remove_erase_ailment(0).is_some());
    assert_eq!(s.ailment_delay(0, 200), 200);
    assert!(s.remove_erase_ailment(0).is_some());
    assert!((s.player_pace() - pace).abs() < 0.001);
    assert!(s.remove_erase_ailment(0).is_none());
}

#[test]
fn plague_eats_tp_and_viruna_ends_it() {
    let mut h = afflicted(Status::Plague, 60, 10);
    h.state.as_mut().tactical.weapon_skill_return(1000);
    let before = h.state.tactical.amount();
    run(&mut h, 180);
    assert_eq!(h.state.tactical.amount(), before - 100);
    assert!(!h.state.as_mut().cure_ailment(0, RecoveryEffect::Curse));
    assert!(h.state.as_mut().cure_ailment(0, RecoveryEffect::Virus));
    assert!(told(&h, Status::Plague, false));
}

#[test]
fn holy_water_ends_a_monster_moves_curse() {
    use crate::inventory::Item;
    let mut h = gear_tests::bare(crate::jobs::Job::Warrior);
    h.state.medicine_available = true;
    h.state.remedies_available = true;
    let career = h.state.career;
    assert!(h.state.medicine.adopt(career, true).unwrap());
    assert!(h.state.as_mut().inventory.add(Item::HolyWater, 1));
    assert!(h.state.medicine_item_blocker(Item::HolyWater).is_some());
    inflict(&mut h, 0, Status::Curse, 120, 25);
    assert_eq!(h.state.medicine_item_blocker(Item::HolyWater), None);
    assert!(send(&mut h, Command::UseMedicine(Item::HolyWater)));
    run(&mut h, 400);
    assert_eq!(h.state.inventory.count(Item::HolyWater), 0);
    assert!(!h.state.friendly_status_ids(0).contains(&Status::Curse.id()));
}

#[test]
fn amnesia_forbids_abilities_and_weapon_skills_only() {
    use crate::job_abilities::Ability;
    let mut h = afflicted(Status::Amnesia, 1, 0);
    assert_eq!(
        h.state.job_ability_blocker(Ability::Berserk),
        Some("You have amnesia")
    );
    assert!(!send(&mut h, Command::UseJobAbility(Ability::Berserk)));
    assert!(!h.state.player_action_blocked());
    run(&mut h, 65);
    assert_ne!(
        h.state.job_ability_blocker(Ability::Berserk),
        Some("You have amnesia")
    );
}

/// Charm and Terror hold the player still; a Charm never for longer than its
/// bound, so that a lone player lives.
#[test]
fn charm_and_terror_hold_the_player_for_a_while() {
    let walk = Command::Input {
        movement: glam::Vec2::X,
        yaw: 0.,
    };
    for (status, word) in [
        (Status::Terror, "You are terrified"),
        (Status::Charm, "You are charmed"),
    ] {
        let mut h = afflicted(status, 300, 0);
        assert!(h.state.player_action_blocked());
        assert_eq!(h.state.held_word(), word);
        assert!(!send(&mut h, walk));
        if status == Status::Charm {
            run(&mut h, u32::from(ailment_actions::CHARM_MOST) + 2);
            assert!(!h.state.player_action_blocked());
            assert!(send(&mut h, walk));
        }
    }
}

/// An alter ego takes what holds or slows it, and no more.
#[test]
fn an_alter_ego_takes_only_what_can_matter_to_it() {
    let mut h = gear_tests::bare(crate::jobs::Job::Warrior);
    for status in [Status::Plague, Status::Curse, Status::Amnesia] {
        inflict(&mut h, 1, status, 60, 10);
        assert!(!h.state.friendly_status_ids(1).contains(&status.id()));
    }
    inflict(&mut h, 1, Status::Slow, 60, 20);
    assert_eq!(h.state.ailment_delay(1, 100), 120);
}

/// Monsters of the field do use such moves.
#[test]
fn monsters_have_moves_with_each_ailment() {
    let table = crate::monster_skills::table();
    for status in [
        Status::Slow,
        Status::Weight,
        Status::Plague,
        Status::Curse,
        Status::Terror,
        Status::Amnesia,
        Status::Charm,
        Status::MaxHpDown,
    ] {
        assert!(
            table
                .derived_moves()
                .iter()
                .any(|m| m.effect == Effect::Status(status)),
            "{status:?}"
        );
    }
}
