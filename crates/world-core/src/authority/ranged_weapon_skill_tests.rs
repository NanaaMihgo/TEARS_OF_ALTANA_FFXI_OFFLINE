//! Real authority regressions for derived ranged WS admission and paid release.
use super::*;
use crate::{
    battle::{Kind, Source},
    inventory::Item,
    jobs::Job,
    ranged_combat::{self, Phase},
    weapon_skills::Id,
};

fn send(host: &mut Authority, command: Command) -> bool {
    host.receive(
        &Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}
fn step(host: &mut Authority, ticks: u16) {
    for _ in 0..ticks {
        host.advance(1. / 60.).unwrap();
    }
}
fn reconcile_engaged_fixture(host: &mut Authority) {
    // The shared ranged fixture supplies an active round directly. Enter it
    // through normal commands before comparing atomic refusals, so actor
    // motion and encounter participants already match that round. Disengage
    // disables automatic player swings while leaving the encounter active.
    assert!(send(host, Command::Engage));
    assert!(send(host, Command::Disengage));
    let target = host.state.practice.unwrap().opponent.npc_id();
    assert_eq!(
        host.state.area_motion.pose(target).unwrap().phase,
        crate::area_motion::Phase::Engaged
    );
    assert!(host.state.practice.unwrap().active());
    assert!(host.state.auto_attack.is_none());
}
fn fixture(id: Id, count: u16) -> Authority {
    fixture_at_level(id, count, 50)
}
fn fixture_at_level(id: Id, count: u16, level: u8) -> Authority {
    let (job, range, ammo) = if id.family() == crate::melee_skills::Skill::Archery {
        (Job::Warrior, 17152, 17330)
    } else {
        (Job::Thief, 17274, 17312)
    };
    let mut host =
        physical_authority_tests::ranged_fixture(job, level, Some(range), Some(ammo), count);
    host.state.weapon_skills_available = true;
    host.state
        .weapon_skills
        .adopt(
            host.state.career,
            host.state.party_battle.physical,
            host.state.tactical.skills,
            true,
        )
        .unwrap();
    for _ in 0..16_384 {
        if host
            .state
            .tactical
            .skills
            .effective(host.state.career, id.family())
            >= id.required_skill()
        {
            break;
        }
        host.state
            .tactical
            .skills
            .train(host.state.career, id.family(), 75);
    }
    assert!(
        host.state
            .tactical
            .skills
            .effective(host.state.career, id.family())
            >= id.required_skill()
    );
    host.state.tactical.weapon_skill_return(2400);
    reconcile_engaged_fixture(&mut host);
    host
}
fn shot(host: &Authority) -> crate::ranged_gear::Shot {
    crate::ranged_gear::shot(
        host.state
            .inventory
            .loadout
            .get(crate::loadout::Slot::Range),
        host.state.inventory.loadout.get(crate::loadout::Slot::Ammo),
        host.state.career,
    )
    .unwrap()
}
fn select_landed_seed(host: &mut Authority, id: Id) {
    let shot = shot(host);
    let round = host.state.practice.unwrap();
    let target = round.opponent.npc_id();
    let position = host
        .state
        .npcs
        .iter()
        .find(|npc| npc.id == target)
        .unwrap()
        .position;
    for _ in 0..10_000 {
        let mut probe = host.state.tactical.skills;
        let outcome = crate::ranged_weapon_skills::resolve(
            id,
            host.state.tactical.amount(),
            ranged_combat::player(&host.state, shot),
            crate::physical::ranged_enemy(&host.state, round),
            position.distance(host.state.player.position),
            Default::default(),
            &mut probe,
        );
        if outcome.damage > 0 {
            return;
        }
        host.state.tactical.skills.roll(100);
    }
    panic!("bounded saved stream must contain a positive ranged WS impact");
}
fn impacts(host: &Authority, id: Id) -> Vec<u16> {
    host.state
        .battle
        .entries()
        .iter()
        .filter_map(|entry| match entry.kind {
            Kind::Hit {
                source: Source::WeaponSkill(actual),
                outgoing: true,
                amount,
                ..
            } if actual == id => Some(amount),
            _ => None,
        })
        .collect()
}

#[test]
fn ranged_ws_both_families_pay_all_tp_one_ammo_and_release_only_the_named_skill() {
    for id in [Id::BowInitiate, Id::ShotInitiate] {
        let mut host = fixture(id, 2);
        select_landed_seed(&mut host, id);
        let shot = shot(&host);
        let ammo = shot.consume.unwrap();
        let skill = host.state.tactical.skills.raw(id.family());
        let hp = host.state.practice.unwrap().enemy_hp;
        assert!(
            send(&mut host, Command::UseWeaponSkill(id)),
            "{:?}",
            host.state.weapon_skill_blocker(id)
        );
        assert_eq!(host.state.tactical.amount(), 0);
        assert_eq!(host.state.inventory.count(ammo), 1);
        assert_eq!(host.state.ranged_weapon_skill.pending(), Some((id, 2400)));
        let paid = host.checkpoint();
        assert!(!send(&mut host, Command::UseWeaponSkill(id)));
        assert!(!send(&mut host, Command::FireRanged));
        assert_eq!(host.checkpoint(), paid);
        step(&mut host, ranged_combat::aim_ticks(shot));
        let hits = impacts(&host, id);
        assert_eq!(hits.len(), 1);
        assert!(hits[0] > 0);
        assert_eq!(host.state.practice.unwrap().enemy_hp, hp - hits[0]);
        assert_eq!(host.state.inventory.count(ammo), 1);
        assert_eq!(
            host.state.tactical.amount(),
            crate::ranged_weapon_skills::tp_return(shot)
        );
        assert_eq!(
            host.state.tactical.skills.raw(id.family()),
            skill,
            "WS cannot train ordinary shot skill"
        );
        assert!(!host.state.ranged_weapon_skill.used());
        assert_eq!(host.state.projectile.phase(), Phase::Aftershot);
        assert!(
            !host.state.battle.entries().iter().any(|entry| matches!(
                entry.kind,
                Kind::Hit {
                    source: Source::Ranged,
                    ..
                }
            )),
            "paid WS must not also release a normal shot"
        );
        step(&mut host, 20);
        assert_eq!(impacts(&host, id).len(), 1);
    }
}

#[test]
fn ranged_ws_last_ammo_continue_preserves_the_paid_mode_and_resolves_once() {
    let id = Id::BowInitiate;
    let mut host = fixture(id, 1);
    select_landed_seed(&mut host, id);
    let shot = shot(&host);
    assert!(send(&mut host, Command::UseWeaponSkill(id)));
    assert_eq!(host.state.inventory.count(Item::StoneArrow), 0);
    assert_eq!(
        host.state.inventory.loadout.get(crate::loadout::Slot::Ammo),
        None
    );
    step(&mut host, 37);
    let saved = host.checkpoint();
    let remaining = host.state.projectile.remaining();
    let mut resumed = fixture(id, 1);
    resumed.restore(saved.clone()).unwrap();
    assert_eq!(
        resumed.state.ranged_weapon_skill.pending(),
        Some((id, 2400))
    );
    step(&mut host, remaining);
    step(&mut resumed, remaining);
    assert_eq!(host.checkpoint(), resumed.checkpoint());
    assert_eq!(impacts(&host, id).len(), 1);
    assert_eq!(host.state.inventory.count(Item::StoneArrow), 0);
    assert_eq!(
        host.state.tactical.amount(),
        crate::ranged_weapon_skills::tp_return(shot)
    );
}

#[test]
fn ranged_ws_pause_freezes_and_cancel_retains_paid_costs_and_recovery() {
    let id = Id::BowInitiate;
    let mut host = fixture(id, 2);
    assert!(send(&mut host, Command::UseWeaponSkill(id)));
    let remaining = host.state.projectile.remaining();
    assert!(send(&mut host, Command::TogglePause));
    step(&mut host, 12);
    assert_eq!(host.state.projectile.remaining(), remaining);
    assert_eq!(host.state.ranged_weapon_skill.pending(), Some((id, 2400)));
    assert!(send(&mut host, Command::TogglePause));
    assert!(send(&mut host, Command::CancelRanged));
    assert_eq!(host.state.projectile.phase(), Phase::Recovery);
    assert!(!host.state.ranged_weapon_skill.used());
    assert_eq!(host.state.projectile.remaining(), ranged_combat::RECOVERY);
    assert_eq!(host.state.tactical.amount(), 0);
    assert_eq!(host.state.inventory.count(Item::StoneArrow), 1);
    assert!(!send(&mut host, Command::FireRanged));
    step(&mut host, ranged_combat::RECOVERY);
    assert_eq!(impacts(&host, id).len(), 0);
    assert!(host.state.projectile.idle());
    assert_eq!(host.state.tactical.amount(), 0);
    assert_eq!(host.state.inventory.count(Item::StoneArrow), 1);
}

#[test]
fn ranged_ws_refuses_missing_tp_throwing_los_wrong_family_and_locked_job_change_atomically() {
    let id = Id::BowInitiate;
    for mode in 0..4 {
        let mut host = fixture(id, 2);
        if mode == 0 {
            host.state.tactical.clear();
        }
        if mode == 1 {
            assert!(host.state.inventory.equip_slot(
                crate::loadout::Slot::Range,
                None,
                host.state.career
            ));
        }
        if mode == 2 {
            host.state.collision = std::sync::Arc::new(CollisionWorld::new([
                [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
                [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
                [[-10., 0., -4.], [10., 8., -4.], [10., 0., -4.]],
                [[-10., 0., -4.], [-10., 8., -4.], [10., 8., -4.]],
            ]));
        }
        let requested = if mode == 3 { Id::ShotInitiate } else { id };
        let before = host.checkpoint();
        assert!(
            !send(&mut host, Command::UseWeaponSkill(requested)),
            "mode{mode}"
        );
        assert_eq!(host.checkpoint(), before, "mode{mode}");
    }
    let mut throwing =
        physical_authority_tests::ranged_fixture(Job::BlackMage, 50, None, Some(17299), 2);
    throwing.state.tactical.weapon_skill_return(2400);
    reconcile_engaged_fixture(&mut throwing);
    let before = throwing.checkpoint();
    assert!(!send(&mut throwing, Command::UseWeaponSkill(id)));
    assert_eq!(throwing.checkpoint(), before);
    let mut paid = fixture(id, 2);
    assert!(send(&mut paid, Command::UseWeaponSkill(id)));
    let before = paid.checkpoint();
    assert!(!send(&mut paid, Command::SelectJob(Job::WhiteMage)));
    assert_eq!(paid.checkpoint(), before);
}

#[test]
fn ranged_ws_movement_or_target_loss_cancels_aim_without_rng_draw_or_refund() {
    let id = Id::BowInitiate;
    for movement in [false, true] {
        let mut host = fixture(id, 2);
        assert!(send(&mut host, Command::UseWeaponSkill(id)));
        let rng = host.state.tactical.skills;
        if movement {
            assert!(send(
                &mut host,
                Command::Input {
                    movement: Vec2::Y,
                    yaw: 0.
                }
            ));
        } else {
            host.state
                .practice
                .as_mut()
                .unwrap()
                .finish(crate::practice::Outcome::Stopped);
        }
        step(&mut host, 1);
        assert_eq!(host.state.projectile.phase(), Phase::Recovery);
        assert!(!host.state.ranged_weapon_skill.used());
        assert_eq!(impacts(&host, id).len(), 0);
        assert_eq!(host.state.inventory.count(Item::StoneArrow), 1);
        assert_eq!(host.state.tactical.amount(), 0);
        assert_eq!(
            host.state.tactical.skills, rng,
            "canceled aim cannot consume hit/damage draws"
        );
    }
}

#[test]
fn ranged_ws_earned_warrior_merits_apply_once_at_release_and_cancel_retains_charge() {
    use crate::merits::{Group2, POINTS_PER_EXCESS};
    let id = Id::BowInitiate;
    fn allocate(host: &mut Authority, charge: bool) {
        assert_eq!(crate::melee_skills::career_level(host.state.career), 75);
        assert!(crate::merits::earning(
            host.state.career,
            crate::job_content::rules_for(host.state.career).unwrap()
        ));
        assert_eq!(host.state.merits.earn(2 * POINTS_PER_EXCESS), 2);
        assert!(host
            .state
            .merits
            .spend(host.state.career, Group2::Savagery)
            .unwrap());
        if charge {
            assert!(host
                .state
                .merits
                .spend(host.state.career, Group2::WarriorsCharge)
                .unwrap());
            assert!(send(host, Command::UseMeritAbility(Group2::WarriorsCharge)));
            assert!(host.state.merits.armed(Group2::WarriorsCharge));
            assert_eq!(host.state.merits.spent(), 2);
        }
        host.state.merits.validate().unwrap();
    }
    fn release(host: &mut Authority, id: Id) {
        let shot = shot(host);
        assert!(send(host, Command::UseWeaponSkill(id)));
        // Isolate the actual paid release from unrelated incoming-attack RNG.
        for _ in 0..ranged_combat::aim_ticks(shot) {
            tick_projectile(&mut host.state).unwrap();
        }
    }
    fn raw_damage(host: &Authority, id: Id) -> u16 {
        let round = host.state.practice.unwrap();
        let position = host
            .state
            .area_motion
            .pose(round.opponent.npc_id())
            .unwrap()
            .position;
        let mut probe = host.state.tactical.skills;
        crate::ranged_weapon_skills::resolve(
            id,
            host.state.tactical.amount(),
            ranged_combat::player(&host.state, shot(host)),
            crate::physical::ranged_enemy(&host.state, round),
            position.distance(host.state.player.position),
            Default::default(),
            &mut probe,
        )
        .damage
    }
    let mut plain = fixture_at_level(id, 2, 75);
    let mut savage = fixture_at_level(id, 2, 75);
    let mut charged = fixture_at_level(id, 2, 75);
    allocate(&mut savage, false);
    allocate(&mut charged, true);
    select_landed_seed(&mut plain, id);
    savage.state.tactical.skills = plain.state.tactical.skills;
    charged.state.tactical.skills = plain.state.tactical.skills;
    let raw = raw_damage(&plain, id);
    let savagery = (u32::from(raw) * 115 / 100) as u16;
    let charge = (u32::from(savagery) * 130 / 100) as u16;
    assert!(raw > 0 && savagery > raw && charge > savagery);
    assert!(charged.state.practice.unwrap().enemy_hp > charge);
    for host in [&mut plain, &mut savage, &mut charged] {
        release(host, id);
    }
    assert_eq!(impacts(&plain, id), vec![raw]);
    assert_eq!(impacts(&savage, id), vec![savagery]);
    assert_eq!(impacts(&charged, id), vec![charge]);
    assert_eq!(plain.state.tactical.skills, savage.state.tactical.skills);
    assert_eq!(plain.state.tactical.skills, charged.state.tactical.skills);
    assert!(!charged.state.merits.armed(Group2::WarriorsCharge));
    for _ in 0..4000 {
        if charged.state.projectile.idle() {
            break;
        }
        tick_projectile(&mut charged.state).unwrap();
    }
    assert!(charged.state.projectile.idle());
    assert_eq!(
        impacts(&charged, id),
        vec![charge],
        "aftershot cannot reapply the merit or damage"
    );
    charged.state.tactical.weapon_skill_return(2400);
    select_landed_seed(&mut charged, id);
    let next = (u32::from(raw_damage(&charged, id)) * 115 / 100) as u16;
    release(&mut charged, id);
    assert_eq!(
        impacts(&charged, id),
        vec![charge, next],
        "next attempt retains Savagery without another Charge"
    );
    let mut cancel = fixture_at_level(id, 2, 75);
    allocate(&mut cancel, true);
    assert!(send(&mut cancel, Command::UseWeaponSkill(id)));
    assert!(cancel.state.merits.armed(Group2::WarriorsCharge));
    assert!(send(&mut cancel, Command::CancelRanged));
    assert!(cancel.state.merits.armed(Group2::WarriorsCharge));
    assert_eq!(cancel.state.tactical.amount(), 0);
    assert_eq!(cancel.state.inventory.count(Item::StoneArrow), 1);
    assert!(impacts(&cancel, id).is_empty());
}
/// A shot takes its aim, one second to put the weapon away and the short
/// wait after it, whatever the ammunition's delay; monsters' hits do not end
/// the aim.
#[test]
fn a_shot_waits_only_shortly_after_its_aim_and_hits_do_not_cancel_it() {
    let mut host = fixture(Id::BowInitiate, 9);
    let shot = shot(&host);
    assert!(send(&mut host, Command::FireRanged));
    let aim = ranged_combat::aim_ticks(shot);
    step(&mut host, aim / 2);
    assert!(host.state.projectile.aiming());
    // Hurt in the middle of it.
    assert!(hurt_player(&mut host.state, 5) > 0);
    step(&mut host, 1);
    assert!(host.state.projectile.aiming(), "the hit cancelled the shot");
    let mut left = 0;
    while host.state.projectile.aiming() {
        step(&mut host, 1);
        left += 1;
        assert!(left < aim);
    }
    assert_eq!(host.state.projectile.phase(), Phase::Aftershot);
    let mut wait = 0;
    while host.state.projectile.busy() {
        step(&mut host, 1);
        wait += 1;
        assert!(wait <= ranged_combat::RETURN_TICKS + ranged_combat::RECOVERY);
    }
    assert_eq!(wait, ranged_combat::RETURN_TICKS + ranged_combat::RECOVERY);
    // Moving does end one.
    assert!(send(&mut host, Command::FireRanged));
    step(&mut host, 5);
    assert!(send(
        &mut host,
        Command::Input {
            movement: Vec2::Y,
            yaw: 0.
        }
    ));
    assert!(!host.state.projectile.aiming());
}
