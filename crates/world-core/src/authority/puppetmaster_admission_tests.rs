//! Actual ordinary commands with explicitly typed prior career eligibility.
//! The service floor and trusted catalog capabilities are analytical inputs,
//! not proof of native town geometry or decoded owned appearances. The real
//! production access table must be enabled; there is no alternate test gate.
use super::*;
use crate::{
    area::{Binding, Definition},
    campaign::{Campaign, INITIAL_HOME, SOUTHERN_SAN_DORIA},
    inventory::Bag,
    jobs::{Career, ChangeContext, Job},
};
use std::sync::Arc;

fn send(h: &mut Authority, command: Command) -> bool {
    let request = Request {
        sequence: h.next_sequence(),
        command,
    };
    let bytes = request.encode().unwrap();
    match command {
        Command::SelectJob(_) => assert_eq!(bytes[9], 17),
        Command::SelectSupportJob(_) => assert_eq!(bytes[9], 57),
        _ => {}
    }
    assert_eq!(Request::decode(&bytes).unwrap(), request);
    h.receive(&bytes).unwrap()
}

fn neutral(h: &mut Authority) {
    // Finish ordinary reconciliation before comparing a refused command.
    for _ in 0..2 {
        send(
            h,
            Command::Input {
                movement: Vec2::ZERO,
                yaw: 0.,
            },
        );
    }
}

fn refused(h: &mut Authority, command: Command) {
    neutral(h);
    let before = Box::new(h.checkpoint());
    assert!(!send(h, command));
    assert_eq!(&h.checkpoint(), before.as_ref());
}

fn configured(missing: Option<usize>) -> Authority {
    assert!(crate::job_access::enabled(Job::Puppetmaster));
    assert_eq!(crate::job_access::blocker(Job::Puppetmaster), None);
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: SOUTHERN_SAN_DORIA,
                area_ordinal: 230,
                entity_slot: 6950,
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            INITIAL_HOME.into(),
        )
        .unwrap(),
    );
    let h = Authority::new_area(
        CollisionWorld::new([
            [[-130., 0., -70.], [-90., 0., -30.], [-90., 0., -70.]],
            [[-130., 0., -70.], [-130., 0., -30.], [-90., 0., -30.]],
        ]),
        Vec2::new(INITIAL_HOME[0], INITIAL_HOME[2]),
        SOUTHERN_SAN_DORIA,
        area,
    )
    .unwrap()
    .with_control_content(true)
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
    .unwrap()
    .with_puppetmaster_trial_source_content(true)
    .unwrap()
    .with_puppetmaster_trial_runtime_content(true)
    .unwrap()
    .with_puppetmaster_stringing_content(true)
    .unwrap()
    .with_puppetmaster_auxiliary_content(true)
    .unwrap()
    .with_puppetmaster_gear_effects_content(true)
    .unwrap()
    .with_puppetmaster_complete_content(true)
    .unwrap();
    // Public builders can leave a stale complete bit while removing a
    // dependency before creation. Actual admission must recheck all of them.
    match missing {
        None => h,
        Some(0) => h.with_puppetmaster_complete_content(false).unwrap(),
        Some(1) => h.with_puppetmaster_trial_source_content(false).unwrap(),
        Some(2) => h.with_puppetmaster_trial_runtime_content(false).unwrap(),
        Some(3) => h.with_puppetmaster_stringing_content(false).unwrap(),
        Some(4) => h.with_puppetmaster_auxiliary_content(false).unwrap(),
        Some(5) => h.with_puppetmaster_gear_effects_content(false).unwrap(),
        Some(6) => h.with_progression_gear_content(false).unwrap(),
        Some(7) => h.with_combat_family_content(false).unwrap(),
        Some(8) => h.with_physical_content(false).unwrap(),
        Some(9) => h.with_attribute_content(false).unwrap(),
        Some(10) => h.with_control_content(false).unwrap(),
        Some(11) => h.with_party_ability_content(false).unwrap(),
        Some(other) => panic!("Unknown missing catalog capability {other}"),
    }
}

fn award_to(career: &mut Career, level: u8) {
    let rules = crate::job_content::rules_for(*career).unwrap();
    let xp = crate::campaign::progression()
        .unwrap()
        .threshold(level)
        .unwrap();
    career.award(xp, rules).unwrap();
    assert_eq!(
        career
            .progress(career.main().unwrap(), rules)
            .unwrap()
            .level,
        level
    );
}

fn career(trained_pup: bool) -> Career {
    // Finite prior EXP is a typed analytical precondition, not a farming claim.
    let mut career = Career::start_campaign_encounters(
        if trained_pup {
            Job::Puppetmaster
        } else {
            Job::Warrior
        },
        Campaign::SanDoria,
    )
    .unwrap();
    if trained_pup {
        award_to(&mut career, 30);
        let rules = crate::job_content::rules_for(career).unwrap();
        assert!(career
            .change_main(
                Job::Warrior,
                ChangeContext {
                    alive: true,
                    at_job_change_location: true,
                    ..Default::default()
                },
                rules,
            )
            .unwrap());
        award_to(&mut career, 40);
    } else {
        award_to(&mut career, 30);
    }
    career
}

fn trade_memories(career: &mut Career) {
    // Actual domain accept/trade/zone producers, with the three prior quest
    // drops explicitly supplied. This is not a claimed Isacio source walk.
    assert!(career.accept_elder_memories().unwrap());
    let mut drops = Bag::default();
    for item in crate::support_job::ITEMS {
        assert!(drops.add(item, 1));
        assert_eq!(career.trade_elder_memories(&mut drops), Some(item));
        assert_eq!(drops.count(item), 0);
    }
    assert!(career.support().pending_zone());
}

fn unlock_support(career: &mut Career) {
    trade_memories(career);
    assert!(career.observe_support_zone());
    assert!(career.support().unlocked());
    assert!(!career.support().pending_zone());
}

fn fixture(missing: Option<usize>, trained_pup: bool, support: bool) -> Box<Authority> {
    let mut h = Box::new(configured(missing));
    let mut career = career(trained_pup);
    if support {
        unlock_support(&mut career);
    }
    h.state.career = career;
    let caps = h.state.resource_caps();
    h.state.health.hp = caps.hp.min(67);
    h.state.magic.clamp_to_cap(caps.mp);
    neutral(&mut h);
    assert_eq!(h.state.job_selection_blocker(), None);
    h
}

#[test]
fn puppetmaster_admission_every_partial_catalog_refuses_actual_main_and_support_atomically() {
    for missing in 0..12 {
        let mut h = fixture(Some(missing), true, true);
        assert_eq!(
            h.state.job_choice_blocker(Job::Puppetmaster),
            Some("Complete Puppetmaster catalog unavailable")
        );
        assert_eq!(
            h.state.support_selection_blocker(Some(Job::Puppetmaster)),
            Some("Complete Puppetmaster catalog unavailable")
        );
        refused(&mut h, Command::SelectJob(Job::Puppetmaster));
        refused(&mut h, Command::SelectSupportJob(Some(Job::Puppetmaster)));
        // Missing PUP content does not remove other completed ordinary jobs.
        assert!(send(&mut h, Command::SelectJob(Job::Monk)));
        assert_eq!(h.state.career.main(), Some(Job::Monk));
    }
}

#[test]
fn puppetmaster_admission_complete_catalog_actual_main_starts_at_one_without_grants() {
    let mut h = fixture(None, false, false);
    let before = Box::new(h.checkpoint());
    let rules = crate::job_content::rules_for(h.state.career).unwrap();
    let warrior = h.state.career.progress(Job::Warrior, rules).unwrap();
    assert_eq!(h.state.job_choice_blocker(Job::Puppetmaster), None);
    assert!(send(&mut h, Command::SelectJob(Job::Puppetmaster)));
    assert_eq!(h.state.career.main(), Some(Job::Puppetmaster));
    assert_eq!(
        h.state
            .career
            .progress(Job::Puppetmaster, rules)
            .unwrap()
            .level,
        1
    );
    assert_eq!(
        h.state
            .career
            .progress(Job::Puppetmaster, rules)
            .unwrap()
            .total_xp,
        0
    );
    assert_eq!(
        h.state.career.progress(Job::Warrior, rules).unwrap(),
        warrior
    );
    assert_eq!(h.state.inventory, before.inventory);
    assert_eq!(h.state.wallet, before.wallet);
    assert_eq!(h.state.puppetmaster_rewards, before.puppetmaster_rewards);
    assert!(!h.state.puppetmaster_rewards.starter_earned());
    assert_eq!(h.state.pets, before.pets);
    assert!(!h.state.pets.player().used());
    assert!(!h.state.puppetmaster_stringing.used());
    assert!(!h.state.puppetmaster_auxiliary.used());
    assert!(!h.state.puppetmaster_gear_effects.used());
    assert_eq!(h.state.inventory.weapon, None);
    assert_eq!(
        h.state.health.hp,
        before.health.hp.min(h.state.resource_caps().hp)
    );
    assert!(h.state.magic.mana <= before.magic.mana);
    refused(&mut h, Command::SelectJob(Job::Puppetmaster));
    assert!(send(&mut h, Command::SelectJob(Job::Warrior)));
    assert_eq!(
        h.state.career.progress(Job::Warrior, rules).unwrap(),
        warrior
    );
}

#[test]
fn puppetmaster_admission_complete_support_still_requires_actual_elder_progress() {
    let mut h = fixture(None, true, false);
    assert_eq!(
        h.state.support_selection_blocker(Some(Job::Puppetmaster)),
        Some("Complete Elder Memories in Selbina at level 18")
    );
    refused(&mut h, Command::SelectSupportJob(Some(Job::Puppetmaster)));
    trade_memories(&mut h.state.career);
    neutral(&mut h);
    assert_eq!(
        h.state.support_selection_blocker(Some(Job::Puppetmaster)),
        Some("Leave Selbina before selecting a support job")
    );
    refused(&mut h, Command::SelectSupportJob(Some(Job::Puppetmaster)));
    assert!(h.state.career.observe_support_zone());
    neutral(&mut h);
    let before = Box::new(h.checkpoint());
    assert_eq!(
        h.state.support_selection_blocker(Some(Job::Puppetmaster)),
        None
    );
    assert!(send(
        &mut h,
        Command::SelectSupportJob(Some(Job::Puppetmaster))
    ));
    assert_eq!(h.state.career.main(), Some(Job::Warrior));
    assert_eq!(h.state.career.support().selected(), Some(Job::Puppetmaster));
    let rules = crate::job_content::rules_for(h.state.career).unwrap();
    assert_eq!(
        h.state.career.support_level_for_selected(rules).unwrap(),
        Some((Job::Puppetmaster, 30))
    );
    assert_eq!(h.state.inventory, before.inventory);
    assert_eq!(h.state.wallet, before.wallet);
    assert_eq!(h.state.pets, before.pets);
    assert!(!h.state.puppetmaster_rewards.starter_earned());
    assert!(h.state.health.hp <= before.health.hp);
    assert!(h.state.magic.mana <= before.magic.mana);
    refused(&mut h, Command::SelectSupportJob(Some(Job::Puppetmaster)));
    assert!(send(&mut h, Command::SelectSupportJob(None)));
    assert_eq!(h.state.career.support().selected(), None);
}

#[test]
fn puppetmaster_admission_real_table_and_service_geometry_still_gate_other_jobs_and_remote_use() {
    let mut h = fixture(None, true, true);
    // Bard is admitted by its row; this catalog lacks the Bard policy set, so
    // the catalog gate (not the row) refuses new Bard main/support entry.
    assert_eq!(crate::job_access::blocker(Job::Bard), None);
    assert_eq!(
        h.state.job_choice_blocker(Job::Bard),
        Some("Complete Bard catalog unavailable")
    );
    refused(&mut h, Command::SelectJob(Job::Bard));
    refused(&mut h, Command::SelectSupportJob(Some(Job::Bard)));
    h.state.player.position.x += 3.;
    assert_eq!(
        h.state.job_choice_blocker(Job::Puppetmaster),
        Some("Approach the San d'Oria home job station")
    );
    refused(&mut h, Command::SelectJob(Job::Puppetmaster));
    refused(&mut h, Command::SelectSupportJob(Some(Job::Puppetmaster)));
}
