//! Ordinary PTK134 master-action disk evidence. Eligibility/merit EXP and finite
//! starting pools are explicit analytical fixtures, not earned human play.
//! Travel below exercises the trusted ordinary arrival adapter, not a road walk.
use super::puppetmaster_damage_record_tests::{
    at_level, capture, send, station_world, step, temporary,
};
use super::puppetmaster_trial_source_record_tests::old134;
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{SaveStore, Snapshot},
};
use std::fs;
use world_core::{
    authority::{Authority, Command, Request},
    inventory::Item,
    jobs::{ChangeContext, Job},
    limit_break::stars,
    loadout::Slot,
    puppetmaster::Ability,
    puppetmaster_rewards::Merit,
};

const ENEMY: u32 = 0x01064007;
const STRINGING_ENEMY: u32 = 0x0109719f;

pub(super) fn eligible134() -> Snapshot {
    let mut saved = at_level(old134(), 70, true);
    // Seed an already-earned shared cap through the existing Stars domain
    // receipt/report, on Warrior. This is setup, not a combat acceptance claim.
    let rules = world_core::job_content::rules_for(saved.career).unwrap();
    let context = ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    assert!(saved
        .career
        .change_main(Job::Warrior, context, rules)
        .unwrap());
    saved
        .career
        .award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(70)
                .unwrap(),
            rules,
        )
        .unwrap();
    let trial = stars::trial(Job::Warrior);
    assert_eq!(saved.inventory.count(trial.testimony), 0);
    assert!(saved.inventory.add(trial.testimony, 1));
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .stars
            .invite(portable_data.career, portable_data.inventory)
    });
    assert!({
        let portable_data = saved.data_mut();
        portable_data.stars.admit(
            &mut portable_data.career,
            trial.ordinal,
            &mut portable_data.inventory,
        )
    });
    assert!(saved.stars.engage());
    assert!(saved.stars.damage_resolved(true, 0));
    assert!({
        let portable_data = saved.data_mut();
        portable_data.stars.leave(&mut portable_data.career)
    }
    .unwrap());
    assert!({
        let portable_data = saved.data_mut();
        portable_data.stars.report(&mut portable_data.career)
    }
    .unwrap());
    saved = at_level(saved.clone(), 75, true);
    assert_eq!(world_core::melee_skills::career_level(saved.career), 75);
    assert_eq!(
        world_core::job_content::rules_for(saved.career)
            .unwrap()
            .level_cap(),
        75
    );
    // Seed earned EXP, then use real paid PWR allocations for rank2 in each
    // category. The action cannot derive eligibility from an unrelated merit.
    assert_eq!(saved.merits.earn(40_000), 4);
    for merit in [
        Merit::RoleReversal,
        Merit::RoleReversal,
        Merit::Ventriloquy,
        Merit::Ventriloquy,
    ] {
        assert!({
            let portable_data = saved.data_mut();
            portable_data.puppetmaster_rewards.spend(
                portable_data.career,
                &mut portable_data.merits,
                merit,
            )
        }
        .unwrap());
    }
    assert_eq!(saved.merits.points(), 0);
    assert_eq!(saved.merits.earned(), 4);
    {
        let portable_data = saved.data_mut();
        portable_data.party_abilities.adopt(
            portable_data.career,
            portable_data.party_battle.physical,
            portable_data.tactical.abilities,
            true,
        )
    }
    .unwrap();
    let animator = Item::decode(17859).unwrap();
    if saved.inventory.count(animator) == 0 {
        assert!(saved.inventory.add(animator, 1));
    }
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .inventory
            .equip_slot(Slot::Range, Some(animator), portable_data.career)
    });
    saved.zone = 42;
    saved.validate().unwrap();
    assert_eq!(&saved.encode()[8..12], &134u32.to_le_bytes());
    saved
}

fn restore_in(mut host: Authority, saved: Snapshot) -> Authority {
    let area = host.state().area.as_ref().unwrap().clone();
    let mut cp = crate::checkpoint(&(saved.clone()));
    if cp.area_identity != area.identity() {
        cp.area_identity = area.identity();
        cp.area_combat = world_core::area_combat::Population::new(&area);
        cp.area_motion =
            world_core::area_motion::Motion::from_population(&area, &cp.area_combat, None);
        cp.steal_claims = if cp.steal.enabled() {
            world_core::steal::Claims::new(&area)
        } else {
            Default::default()
        };
        cp.practice = None;
        cp.position = glam::Vec3::ZERO;
    }
    host.restore(cp.clone()).unwrap();
    host
}
pub(super) fn field(saved: Snapshot) -> Authority {
    // Keep the original134 area100 fixture exact. New Stringing records use
    // source151's registered high priest in a separately labelled analytical
    // population. Install complete capability before either adopted restore.
    let area = if saved.puppetmaster_stringing.used() {
        // Analytical population/floor only. The source151 actor and its real
        // registered native level/HP/damage remain owned by the enemy catalog;
        // a high-HP target survives both actual Inferno contacts for recovery.
        use world_core::area::{Actor, Binding, Definition, Role};
        let enemy = world_core::enemies::builtin()
            .unwrap()
            .actor(STRINGING_ENEMY)
            .unwrap();
        std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: saved.zone,
                    area_ordinal: 151,
                    entity_slot: 6871,
                    entity_source: 31,
                    area_source: 41,
                },
                vec![Actor {
                    id: STRINGING_ENEMY,
                    source_row: STRINGING_ENEMY & 0xfff,
                    name: enemy.key.clone(),
                    home: glam::Vec3::new(14., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                }],
                glam::Vec3::ZERO,
            )
            .unwrap(),
        )
    } else {
        let base = super::beastmaster_record_tests::source_authority(old134(), true);
        base.state().area.as_ref().unwrap().clone()
    };
    let host = Authority::new_area(
        world_core::collision::CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]),
        glam::Vec2::ZERO,
        saved.zone,
        area,
    )
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_clouds_content(true)
    .unwrap()
    .with_royal_content(true)
    .unwrap()
    .with_stars_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_party_ability_content(true)
    .unwrap();
    let host = if saved.puppetmaster_stringing.used() {
        host.with_puppetmaster_trial_source_content(true)
            .unwrap()
            .with_puppetmaster_trial_runtime_content(true)
            .unwrap()
            .with_puppetmaster_stringing_content(true)
            .unwrap()
    } else {
        host
    };
    restore_in(host, saved.clone())
}
fn station(saved: Snapshot) -> Authority {
    let host = station_world(saved.zone)
        .with_party_ability_content(true)
        .unwrap();
    restore_in(host, saved.clone())
}

pub(super) fn select(host: &mut Authority) {
    let enemy = if host.state().puppetmaster_stringing.used() {
        STRINGING_ENEMY
    } else {
        ENEMY
    };
    if host.state().selected_target != Some(enemy) {
        assert!(send(host, Command::SelectTarget(Some(enemy))));
    }
}

fn actual177(host: &mut Authority, ability: Ability) {
    let packet = Request {
        sequence: host.next_sequence(),
        command: Command::UsePuppetmasterAbility(ability),
    }
    .encode()
    .unwrap();
    assert_eq!(packet[9], 177);
    assert_eq!(packet[20], ability as u8);
    assert!(host.receive(&packet).unwrap());
}

pub(super) fn approach(host: &mut Authority) {
    // Walk across the analytical floor to its registered field actor. Both
    // bounded fixture populations place that actor fourteen metres from spawn.
    assert!(send(
        host,
        Command::Input {
            movement: glam::Vec2::X,
            yaw: 0.,
        }
    ));
    for _ in 0..600 {
        if host
            .state()
            .player
            .position
            .distance(glam::Vec3::new(14., 0., 0.))
            <= 2.
        {
            break;
        }
        step(host, 1);
    }
    send(
        host,
        Command::Input {
            movement: glam::Vec2::ZERO,
            yaw: 0.,
        },
    );
    assert!(
        host.state()
            .player
            .position
            .distance(glam::Vec3::new(14., 0., 0.))
            <= 2.
    );
}

fn refused_timing_restore(host: &mut Authority, saved: Snapshot) {
    let round = saved.practice.unwrap();
    assert!(round.player_swing.is_some());
    assert_eq!(round.hands(), 2);
    assert!(world_core::weapon_timing::validate_with_puppetmaster(
        &round,
        saved.career,
        saved.inventory,
        saved.special,
        saved.real_magic.support_enabled(),
        world_core::weapon_timing::JobEffects {
            dark_knight: saved.dark_knight,
            merits: saved.dark_knight_rewards.merits(),
            ranger: saved.ranger,
            samurai: saved.samurai,
            dragoon: saved.dragoon,
        },
        saved.puppetmaster_toolkit.adopted(),
    )
    .is_err());
    assert!(saved.validate().is_err());
    let before = Box::new(host.checkpoint());
    assert!(host.restore(crate::checkpoint(&(saved.clone()))).is_err());
    assert!(host.checkpoint() == *before);
}

#[test]
fn puppetmaster_master_actions_actual177_two_disk_continues_and_ordinary_travel_keep_paid_state() {
    let mut host = field(eligible134());
    let initial = capture(&host, eligible134());
    approach(&mut host);
    actual177(&mut host, Ability::Activate);
    step(&mut host, 1);
    assert!(host.state().pets.player().placed());
    select(&mut host);
    assert!(send(&mut host, Command::Engage));
    assert!(send(&mut host, Command::Attack));
    assert!(host.state().practice.is_some_and(|r| r.active()));

    // Seed finite HP/MP/TP and both hate components after genuine placement and
    // real encounter admission. Master PUP MP cap0 is explicitly inapplicable;
    // the automaton has a nonzero MP pool with a real debit instead.
    let mut cp = host.checkpoint();
    assert!(cp.health.hp > 571);
    cp.health.hp = 201;
    cp.practice.as_mut().unwrap().player_hp = 201;
    let max_pet_hp = cp.pets.player().hp();
    assert!(max_pet_hp > 571);
    assert_ne!(max_pet_hp, initial.resource_caps().hp);
    assert_eq!(
        cp.pets.player_mut().receive_damage(max_pet_hp - 571),
        max_pet_hp - 571
    );
    assert!(cp.pets.player_mut().spend_mp(37));
    assert_eq!(cp.pets.player_mut().grant_tp(675), 675);
    cp.tactical.normal_impact(true, 1, 480);
    assert!(cp.tactical.amount() > 0);
    {
        let portable_data = cp.data_mut();
        portable_data
            .enmity
            .set_entry(ENEMY, 0, 901, 407, 42, portable_data.area_identity)
    }
    .unwrap();
    cp.pets.player_mut().set_enmity(ENEMY, 37, 59).unwrap();
    host.restore(cp.clone()).unwrap();
    select(&mut host);
    let before = host.checkpoint();
    assert!(before.pets.player().mp() > 0);
    assert!(before.pets.player().mp() < before.pets.player().caps().mp);
    actual177(&mut host, Ability::RoleReversal);
    let reversed = host.checkpoint();
    assert_eq!(
        (reversed.health.hp, reversed.pets.player().hp()),
        (571, 201)
    );
    assert_eq!(reversed.practice.unwrap().player_hp, 571);
    assert_eq!(reversed.magic, before.magic);
    assert_eq!(reversed.tactical.amount(), before.tactical.amount());
    assert_eq!(reversed.pets.player().mp(), before.pets.player().mp());
    assert_eq!(reversed.pets.player().tp(), before.pets.player().tp());
    assert_eq!(
        reversed.pets.player().profile_reference(),
        before.pets.player().profile_reference()
    );
    assert_eq!(
        reversed.pets.player().generation(),
        before.pets.player().generation()
    );
    actual177(&mut host, Ability::Ventriloquy);
    let paid = capture(&host, initial.clone());
    assert_eq!(paid.enmity.entry(ENEMY, 0), Some((37, 59)));
    assert_eq!(paid.pets.player().enmity_entry(ENEMY), Some((901, 407)));
    assert_eq!((paid.health.hp, paid.pets.player().hp()), (571, 201));
    assert_eq!(paid.pets.player().mp(), before.pets.player().mp());
    assert_eq!(paid.pets.player().tp(), before.pets.player().tp());
    let role_clock = Ability::RoleReversal.recast(paid.puppetmaster_rewards.merits());
    let vent_clock = Ability::Ventriloquy.recast(paid.puppetmaster_rewards.merits());
    assert_eq!(role_clock, 270 * 60);
    assert_eq!(vent_clock, 55 * 60);
    assert_eq!(paid.puppetmaster.recast(Ability::RoleReversal), role_clock);
    assert_eq!(paid.puppetmaster.recast(Ability::Ventriloquy), vent_clock);
    paid.validate().unwrap();
    let swing = paid.practice.unwrap();
    assert!(swing.player_swing.is_some());
    assert_eq!((swing.hands(), swing.cycle_ticks), (2, 360));
    let mut missing = paid.clone();
    missing.puppetmaster_toolkit = Default::default();
    refused_timing_restore(&mut host, missing.clone());
    let mut wrong_family = paid.clone();
    assert!(wrong_family.inventory.add(Item::BronzeKnife, 1));
    assert!({
        let portable_data = wrong_family.data_mut();
        portable_data.inventory.equip_slot(
            Slot::Main,
            Some(Item::BronzeKnife),
            portable_data.career,
        )
    });
    wrong_family
        .inventory
        .loadout
        .validate(wrong_family.inventory, wrong_family.career)
        .unwrap();
    refused_timing_restore(&mut host, wrong_family.clone());
    // The real MNK75 pair interval is registered, but PUP75 has its own earned
    // tier. Preserve the actual swing elapsed while forging only its interval.
    let mut accelerated = paid.clone();
    let round = accelerated.practice.as_mut().unwrap();
    round.cycle_ticks = 300;
    round.cooldown = 300 - round.player_swing.unwrap();
    refused_timing_restore(&mut host, accelerated.clone());

    let root = temporary("master-actions-two-continues");
    let profile = Profile::new("PupMasterActions".into()).unwrap();
    let store = Store::new(&root, &profile).unwrap();
    let journal = Journal::new(&profile, paid.clone()).unwrap().first_commit();
    store.commit(None, &journal).unwrap();
    let save_store = SaveStore::new(&root, paid.zone);
    save_store.write(paid.clone()).unwrap();
    let cold = store.load().unwrap().unwrap();
    assert_eq!(cold.active(), paid.clone());
    assert_eq!(save_store.read().unwrap(), paid.clone());
    let mut resumed = field(cold.active());
    assert_eq!(resumed.checkpoint(), host.checkpoint());
    select(&mut resumed);
    let unchanged = resumed.checkpoint();
    assert!(!send(
        &mut resumed,
        Command::UsePuppetmasterAbility(Ability::RoleReversal)
    ));
    assert!(!send(
        &mut resumed,
        Command::UsePuppetmasterAbility(Ability::Ventriloquy)
    ));
    assert_eq!(resumed.checkpoint(), unchanged.clone());

    // Let the real pair finish out of reach through ordinary movement. This
    // retains genuine paid recovery, rather than clearing/injecting a swing.
    for timeline in [&mut host, &mut resumed] {
        assert!(send(
            timeline,
            Command::Input {
                movement: -glam::Vec2::X,
                yaw: 0.
            }
        ));
        step(timeline, 60);
        send(
            timeline,
            Command::Input {
                movement: glam::Vec2::ZERO,
                yaw: 0.,
            },
        );
    }
    assert!(host.checkpoint() == resumed.checkpoint());
    let recovery = capture(&host, paid.clone());
    let round = recovery.practice.unwrap();
    assert!(round.active());
    assert!(round.player_swing.is_none());
    assert_eq!((round.hands(), round.cycle_ticks), (2, 360));
    assert!(round.cooldown > 0);
    recovery.validate().unwrap();
    let recovered = cold.checkpoint(recovery.clone()).unwrap();
    store.commit(Some(cold.revision()), &recovered).unwrap();
    save_store.write(recovery.clone()).unwrap();
    let cold = store.load().unwrap().unwrap();
    assert_eq!(cold.active(), recovery.clone());
    assert_eq!(save_store.read().unwrap(), recovery.clone());
    resumed = field(cold.active());
    assert!(host.checkpoint() == resumed.checkpoint());

    // Settle the real low-level native encounter through ordinary Deploy and
    // combat ticks on both timelines. Continue cannot replay either exchange or
    // refill; the finite automaton participates through its actual controller.
    actual177(&mut host, Ability::Deploy);
    actual177(&mut resumed, Ability::Deploy);
    let mut elapsed = 60;
    while host.state().practice.is_some_and(|r| r.active()) && elapsed < 1200 {
        step(&mut host, 1);
        step(&mut resumed, 1);
        elapsed += 1;
    }
    assert!(elapsed < 1200, "actual encounter did not settle");
    assert!(host.state().health.hp > 0);
    assert_eq!(host.checkpoint(), resumed.checkpoint());

    // Trusted travel adapter only: actual battle is finished, then the ordinary
    // arrival projector owns clearing old scene/hate/pending bindings. No route
    // movement, loading screen, or human road-walk acceptance is claimed.
    let outgoing = crate::snapshot_checkpoint(
        &(host.pet_departure_checkpoint().unwrap()),
        paid.zone,
        crate::saved_camera(&(paid.clone())),
    );
    outgoing.validate().unwrap();
    let mut home_seed = eligible134();
    home_seed.zone = world_core::campaign::SOUTHERN_SAN_DORIA;
    let home_host = station(home_seed.clone());
    let home = capture(&home_host, home_seed.clone());
    let arrival = cold.arrive(outgoing.clone(), home.clone()).unwrap();
    assert_eq!(arrival.health.hp, outgoing.health.hp);
    assert_eq!(arrival.magic, outgoing.magic);
    assert_eq!(arrival.tactical.amount(), outgoing.tactical.amount());
    assert_eq!(arrival.pets.player().hp(), outgoing.pets.player().hp());
    assert_eq!(arrival.pets.player().mp(), outgoing.pets.player().mp());
    assert_eq!(arrival.pets.player().tp(), outgoing.pets.player().tp());
    assert_eq!(
        arrival.pets.player().generation(),
        outgoing.pets.player().generation()
    );
    assert_eq!(
        arrival.puppetmaster.recast(Ability::RoleReversal),
        // Two minutes, less than the record's five, and the merit's part.
        role_clock - 150 * 60 - elapsed
    );
    assert_eq!(
        arrival.puppetmaster.recast(Ability::Ventriloquy),
        vent_clock - elapsed
    );
    assert!(arrival.enmity.is_empty());
    assert!(arrival.pets.player().enmity_entry(ENEMY).is_none());
    assert!(arrival.pets.player().target().is_none());
    assert!(arrival.pets.player().pending().is_none());
    assert!(!arrival.pets.player().placed());
    let traveled = cold.travel(outgoing.clone(), arrival.clone()).unwrap();
    store.commit(Some(cold.revision()), &traveled).unwrap();
    let mut quiet = station(arrival.clone());
    let midpoint = vent_clock / 2;
    assert!(elapsed < midpoint);
    step(&mut quiet, (midpoint - elapsed) as usize);
    let halfway = capture(&quiet, arrival);
    assert_eq!(
        halfway.puppetmaster.recast(Ability::RoleReversal),
        role_clock - 150 * 60 - midpoint
    );
    assert_eq!(
        halfway.puppetmaster.recast(Ability::Ventriloquy),
        vent_clock - midpoint
    );
    let transaction = traveled.checkpoint(halfway.clone()).unwrap();
    store
        .commit(Some(traveled.revision()), &transaction)
        .unwrap();
    let home_save = SaveStore::new(&root, halfway.zone);
    home_save.write(halfway.clone()).unwrap();
    let second = store.load().unwrap().unwrap();
    assert_eq!(second.active(), halfway.clone());
    assert_eq!(home_save.read().unwrap(), halfway.clone());
    let mut second_continue = station(second.active());
    assert_eq!(second_continue.checkpoint(), quiet.checkpoint());
    let before_repeat = second_continue.checkpoint();
    assert!(!send(
        &mut second_continue,
        Command::UsePuppetmasterAbility(Ability::RoleReversal)
    ));
    assert_eq!(second_continue.checkpoint(), before_repeat.clone());
    step(&mut quiet, 180);
    step(&mut second_continue, 180);
    assert_eq!(second_continue.checkpoint(), quiet.checkpoint());
    assert_eq!(second.world_count(), 2);
    assert!(world_core::job_access::capabilities(Job::Puppetmaster).complete());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_master_slow_gravity_pair_admits_and_continues_with_exact_adopted_context() {
    let mut saved = eligible134();
    // Finite, owned fixture equipment and seeded received statuses. This proves
    // their actual consumers/paired admission, not acquisition or enemy AI.
    for (slot, item) in [
        (Slot::Main, Item::MythrilClaws),
        (Slot::Back, Item::AuthoredHasteGear),
    ] {
        if saved.inventory.count(item) == 0 {
            assert!(saved.inventory.add(item, 1));
        }
        assert!({
            let portable_data = saved.data_mut();
            portable_data
                .inventory
                .equip_slot(slot, Some(item), portable_data.career)
        });
    }
    {
        let portable_data = saved.data_mut();
        portable_data
            .party_battle
            .traits_extra
            .adopt(portable_data.career, true)
    }
    .unwrap();
    let mut host = field(saved.clone());
    approach(&mut host);
    actual177(&mut host, Ability::Activate);
    step(&mut host, 1);
    let mut cp = host.checkpoint();
    let key = cp
        .puppetmaster_feedback
        .allocate(world_core::pets::Target::Friendly(
            world_core::pets::Recipient::Player,
        ))
        .unwrap();
    let cell = cp.puppetmaster_circuits.allocate_cell(key).unwrap();
    cell.slow_power = 25;
    cell.slow_remaining = 600;
    assert!(cp.party_battle.traits_extra.apply_gravity(0, 600) > 0);
    host.restore(cp.clone()).unwrap();
    assert_eq!(host.state().attack_cycle(), 926);
    select(&mut host);
    assert!(send(&mut host, Command::Engage));
    assert!(send(&mut host, Command::Attack));
    let pending = capture(&host, saved.clone());
    assert_eq!(pending.practice.unwrap().cycle_ticks, 926);
    assert_eq!(pending.practice.unwrap().hands(), 2);
    assert!(pending.practice.unwrap().player_swing.is_some());
    pending.validate().unwrap();
    let mut unadopted = pending.clone();
    unadopted.puppetmaster_toolkit = Default::default();
    refused_timing_restore(&mut host, unadopted.clone());
    let root = temporary("master-slow-gravity-pending");
    let profile = Profile::new("PupSlowedPair".into()).unwrap();
    let store = Store::new(&root, &profile).unwrap();
    let journal = Journal::new(&profile, pending.clone())
        .unwrap()
        .first_commit();
    store.commit(None, &journal).unwrap();
    let single = SaveStore::new(&root, pending.zone);
    single.write(pending.clone()).unwrap();
    let continued = field(store.load().unwrap().unwrap().active());
    assert_eq!(single.read().unwrap(), pending.clone());
    assert!(continued.checkpoint() == host.checkpoint());
    fs::remove_dir_all(root).unwrap();
}
