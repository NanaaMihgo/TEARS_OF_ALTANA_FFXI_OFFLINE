//! Append-only Dark Knight records, paid Continue and shared-character travel.
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, WAVE_B_SIZE, WAVE_D_DRK_SIZE},
};
use std::{
    fs,
    sync::atomic::{AtomicU64, Ordering},
};
use world_core::{
    authority::{Authority, Command, Request},
    dark_knight::{Ability, UseContext},
    dark_magic::Spell,
    jobs::{ChangeContext, Job},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn temporary(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "ffxi-dark-knight-{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}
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
fn legacy() -> Snapshot {
    let mut saved = save::tests::wave_a_sample();
    {
        let portable_data = saved.data_mut();
        portable_data.afflictions.adopt(portable_data.career, true)
    }
    .unwrap();
    {
        let portable_data = saved.data_mut();
        portable_data.party_battle.attributes.adopt(
            portable_data.career,
            portable_data.inventory,
            true,
        )
    }
    .unwrap();
    {
        let portable_data = saved.data_mut();
        portable_data.party_battle.physical.adopt(
            portable_data.career,
            portable_data.party_battle.attributes,
            portable_data.tactical.skills,
            true,
        )
    }
    .unwrap();
    assert!(saved
        .inventory
        .add(world_core::inventory::Item::FieldNeck20, 1));
    saved.validate().unwrap();
    assert_eq!(&saved.encode()[8..12], &120u32.to_le_bytes());
    saved
}
fn self_cast_authority(saved: Snapshot) -> Authority {
    use world_core::{
        area::{Binding, Definition},
        collision::CollisionWorld,
    };
    let area = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: saved.zone,
                area_ordinal: 100,
                entity_slot: 6820,
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap(),
    );
    let mut host = Authority::new_area(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        glam::Vec2::ZERO,
        saved.zone,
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
    let mut cp = crate::checkpoint(&(saved.clone()));
    cp.position = glam::Vec3::ZERO;
    cp.motion = Default::default();
    cp.area_identity = area.identity();
    cp.area_combat = world_core::area_combat::Population::new(&area);
    cp.area_motion = world_core::area_motion::Motion::from_population(&area, &cp.area_combat, None);
    cp.steal_claims = if cp.steal.enabled() {
        world_core::steal::Claims::new(&area)
    } else {
        Default::default()
    };
    cp.party_battle.arrive();
    cp.field_magic.arrive();
    host.restore(cp.clone()).unwrap();
    host
}

fn advanced() -> Snapshot {
    use world_core::limit_break::stars;
    let mut saved = legacy();
    {
        let portable_data = saved.data_mut();
        portable_data.inventory.equip(None, portable_data.career)
    };
    let rules = world_core::job_content::rules_for(saved.career).unwrap();
    assert!(saved
        .career
        .change_main(
            Job::DarkKnight,
            ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            },
            rules
        )
        .unwrap());
    saved
        .career
        .select_support(
            None,
            ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(saved.career.support().selected(), None);
    assert_eq!(world_core::paladin::auto_refresh(saved.career), 0);
    {
        let portable_data = saved.data_mut();
        portable_data.paladin.reconcile(
            portable_data.career,
            true,
            portable_data.paladin_rewards.merits(),
        )
    };
    {
        let portable_data = saved.data_mut();
        portable_data
            .support_abilities
            .reconcile(portable_data.career, true)
    };
    {
        let portable_data = saved.data_mut();
        portable_data
            .mnk_toolkit
            .reconcile(portable_data.career, true)
    };
    {
        let portable_data = saved.data_mut();
        portable_data.tactical.abilities.reconcile(
            portable_data.career,
            true,
            portable_data.party_battle,
        )
    };
    {
        let portable_data = saved.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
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
    assert!(saved
        .inventory
        .add(world_core::inventory::Item::DarkKnightTestimony, 1));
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
            stars::DARK_KNIGHT_TRIAL.ordinal,
            &mut portable_data.inventory,
        )
    });
    assert!(saved.stars.engage());
    assert!(saved
        .stars
        .damage_resolved(true, stars::DARK_KNIGHT_TRIAL.hp / 5));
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
    let rules = world_core::job_content::rules_for(saved.career).unwrap();
    {
        let portable_data = saved.data_mut();
        portable_data.career.award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(75)
                .unwrap()
                .saturating_sub(portable_data.career.xp_of(Job::DarkKnight)),
            rules,
        )
    }
    .unwrap();
    let caps = world_core::resources::caps(saved.career);
    saved.health.hp = caps.hp;
    saved.magic.mana = caps.mp;
    saved.validate().unwrap();
    saved
}
fn destination(mut saved: Snapshot) -> Snapshot {
    use world_core::area::{Actor, Binding, Definition, Role};
    let landscape = world_core::landscapes::VERIFIED
        .iter()
        .find(|row| row.area == 100)
        .unwrap();
    let area = Definition::new_with_spawn(
        Binding {
            scene: landscape.scene,
            area_ordinal: 100,
            entity_slot: 6820,
            entity_source: 91,
            area_source: 92,
        },
        vec![Actor {
            id: 0x01064007,
            source_row: 7,
            name: "Destination fixture".into(),
            role: Role::Hostile,
            home: glam::Vec3::new(8., 0., 0.),
            radius: 0.3,
            height: 1.8,
        }],
        glam::Vec3::ZERO,
    )
    .unwrap();
    saved.zone = landscape.scene;
    saved.position = [0.; 3];
    saved.area_identity = area.identity();
    saved.area_combat = world_core::area_combat::Population::new(&area);
    saved.area_motion =
        world_core::area_motion::Motion::from_population(&area, &saved.area_combat, None);
    saved.steal_claims = if saved.steal.enabled() {
        world_core::steal::Claims::new(&area)
    } else {
        Default::default()
    };
    saved.practice = None;
    saved.dark_knight.arrive();
    saved.dark_magic.leave_area();
    saved.party_battle.arrive();
    saved.field_magic.arrive();
    saved
}

#[test]
fn dark_knight_save121_appends_rewards_and_keeps_every_legacy120_payload_byte() {
    let old = legacy();
    let previous = old.encode();
    let mut current = old.clone();
    let mut record = current.dark_knight_rewards.encode();
    // A discarded, previously earned artifact leaves its once-only receipt.
    record[16] = 1;
    current.dark_knight_rewards = world_core::dark_knight_rewards::State::decode(&record).unwrap();
    current.validate().unwrap();
    let bytes = current.encode();
    assert_eq!(&bytes[8..12], &121u32.to_le_bytes());
    assert_eq!(bytes.len(), WAVE_D_DRK_SIZE);
    assert_eq!(bytes.len() - previous.len(), 96 + 128 + 32);
    assert_eq!(&bytes[..8], &previous[..8]);
    assert_eq!(&bytes[12..WAVE_B_SIZE - 8], &previous[12..WAVE_B_SIZE - 8]);
    assert_eq!(Snapshot::decode(&bytes).unwrap(), current.clone());
    let decoded = Snapshot::decode(&previous).unwrap();
    assert_eq!(decoded.clone(), old.clone());
    assert!(
        !decoded.dark_knight.used()
            && !decoded.dark_magic.used()
            && !decoded.dark_knight_rewards.used()
    );
    assert!(std::panic::catch_unwind(|| current.encode_extended(120)).is_err());
    for at in [
        WAVE_B_SIZE - 8,
        WAVE_B_SIZE + 88,
        WAVE_B_SIZE + 96,
        WAVE_D_DRK_SIZE - 9,
    ] {
        let mut bad = bytes.clone();
        bad[at] ^= 0x80;
        let end = bad.len() - 8;
        let hash = save::fingerprint(&bad[..end]);
        bad[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(
            Snapshot::decode(&bad).is_err(),
            "corrupt appended byte {at}"
        );
    }
}

#[test]
fn dark_knight_paid_self_cast_disk_continue_completes_once_without_second_mp_cost() {
    let mut ready = advanced();
    ready.zone = 42;
    ready.position = [0.; 3];
    let mut host = self_cast_authority(ready.clone());
    let mut cp = host.checkpoint();
    assert!(cp.inventory.add(Spell::DreadSpikes.scroll_item(), 1));
    host.restore(cp.clone()).unwrap();
    assert!(send(
        &mut host,
        Command::LearnDarkScroll(Spell::DreadSpikes)
    ));
    let mana = host.state().magic.mana;
    assert!(send(&mut host, Command::CastDark(Spell::DreadSpikes)));
    let paid = crate::snapshot_checkpoint(
        &(host.checkpoint()),
        42,
        crate::saved_camera(&(ready.clone())),
    );
    assert_eq!(paid.magic.mana, mana - Spell::DreadSpikes.definition().mp);
    assert!(paid.dark_magic.cast().is_some());
    let root = temporary("paid-save121");
    let store = SaveStore::new(&root, 42);
    store.write(paid.clone()).unwrap();
    let loaded = store.read().unwrap();
    assert_eq!(loaded, paid.clone());
    let mut continued = self_cast_authority(loaded.clone());
    assert_eq!(continued.state().magic.mana, paid.magic.mana);
    let remaining = continued.state().dark_magic.cast().unwrap().remaining;
    for _ in 0..remaining {
        continued.advance(1. / 60.).unwrap();
    }
    assert!(continued.state().dark_magic.cast().is_none());
    assert!(continued.state().dark_magic.dread_pool() > 0);
    assert_eq!(continued.state().magic.mana, paid.magic.mana);
    let ticks = continued.state().dark_magic.dread_remaining();
    continued.advance(1. / 60.).unwrap();
    assert_eq!(continued.state().dark_magic.dread_remaining(), ticks - 1);
    assert_eq!(continued.state().magic.mana, paid.magic.mana);
    assert!(!send(&mut continued, Command::CastDark(Spell::DreadSpikes)));
    let finished = crate::snapshot_checkpoint(
        &(continued.checkpoint()),
        42,
        crate::saved_camera(&(loaded)),
    );
    store.write(finished.clone()).unwrap();
    assert_eq!(store.read().unwrap(), finished.clone());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn dark_knight_journal105_retains_paid_timers_rewards_and_backed_up_legacy_worlds() {
    let old = legacy();
    let profile = Profile::new("Explorer".into()).unwrap();
    let first = Journal::new(&profile, old.clone()).unwrap();
    let mut source = advanced();
    {
        let portable_data = source.data_mut();
        portable_data.dark_knight.begin(
            portable_data.career,
            Ability::LastResort,
            UseContext {
                ready: true,
                hp: portable_data.health.hp,
                max_hp: portable_data.health.hp,
                ..Default::default()
            },
            Default::default(),
        )
    }
    .unwrap();
    let mut record = source.dark_knight_rewards.encode();
    record[16] = 1;
    source.dark_knight_rewards = world_core::dark_knight_rewards::State::decode(&record).unwrap();
    let next = first.checkpoint(source.clone()).unwrap();
    let arrived = next
        .arrive(source.clone(), destination(old.clone()))
        .unwrap();
    assert_eq!(arrived.dark_knight, source.dark_knight);
    assert_eq!(arrived.dark_knight_rewards, source.dark_knight_rewards);
    let traveled = next.travel(source.clone(), arrived.clone()).unwrap();
    let root = temporary("journal105");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &first).unwrap();
    let old_bytes = fs::read(store.path()).unwrap();
    assert_eq!(&old_bytes[8..12], &104u32.to_le_bytes());
    store.commit(Some(first.revision()), &next).unwrap();
    let bytes = fs::read(store.path()).unwrap();
    assert_eq!(&bytes[8..12], &105u32.to_le_bytes());
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        save::fingerprint(&old_bytes)
    ));
    assert_eq!(fs::read(backup).unwrap(), old_bytes);
    store.commit(Some(next.revision()), &traveled).unwrap();
    assert_eq!(store.load().unwrap().unwrap(), traveled);
    let revisit = traveled.arrive(arrived.clone(), source.clone()).unwrap();
    assert_eq!(revisit.dark_knight, source.dark_knight);
    assert_eq!(revisit.dark_knight_rewards.count(), 1);
    assert_eq!(revisit.career.main(), Some(Job::DarkKnight));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn dark_knight_records_refuse_dead_or_wrong_scene_pending_cast_and_unearned_merits() {
    let mut source = advanced();
    assert!({
        let portable_data = source.data_mut();
        portable_data
            .dark_magic
            .learn(portable_data.career, Spell::DreadSpikes)
    });
    assert!({
        let portable_data = source.data_mut();
        portable_data.dark_magic.begin(
            portable_data.career,
            Spell::DreadSpikes,
            world_core::dark_magic::CastContext {
                ready: true,
                mana: portable_data.magic.mana,
                scene: portable_data.zone,
                ..Default::default()
            },
        )
    });
    source.magic.mana -= Spell::DreadSpikes.definition().mp;
    source.validate().unwrap();
    let mut dead = source.clone();
    dead.health.hp = 0;
    assert!(dead.validate().is_err());
    let mut elsewhere = source.clone();
    elsewhere.zone ^= 1;
    assert!(elsewhere.validate().is_err());
    let profile = Profile::new("Explorer".into()).unwrap();
    let journal = Journal::new(&profile, source.clone()).unwrap();
    assert!(
        journal
            .arrive(source.clone(), destination(source.clone()))
            .is_err(),
        "pending paid dark cast blocks travel"
    );
    source.dark_magic.cancel();
    source.merits.earn(world_core::merits::POINTS_PER_EXCESS);
    let mut ranks = source.dark_knight_rewards.encode();
    ranks[17] = 2;
    source.dark_knight_rewards = world_core::dark_knight_rewards::State::decode(&ranks).unwrap();
    assert!(
        source.validate().is_err(),
        "job ranks cannot duplicate carried earned points"
    );
}
