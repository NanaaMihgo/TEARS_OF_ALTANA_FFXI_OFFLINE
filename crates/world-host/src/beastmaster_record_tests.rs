//! Independent125/109 integration: paid supplies, actual Ready, disk and travel.
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, BEASTMASTER_SIZE, BEASTMASTER_STATE_SIZE, PET_SIZE},
};
use std::{
    fs,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use world_core::{
    authority::{Authority, Command, Request},
    beastmaster::{Ability, MoveId},
    inventory::Item,
    jobs::{ChangeContext, Job},
    loadout::Slot,
};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn temporary(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "ffxi-bst-{label}-{}-{}",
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
fn capture(host: &Authority, camera: Snapshot) -> Snapshot {
    crate::snapshot_checkpoint(
        &(host.checkpoint()),
        world_core::campaign::SOUTHERN_SAN_DORIA,
        crate::saved_camera(&(camera.clone())),
    )
}
fn vendor(saved: Snapshot) -> Authority {
    source_authority(saved.clone(), false)
}
pub(crate) fn source_authority(saved: Snapshot, field: bool) -> Authority {
    use world_core::{
        area::{Actor, Binding, Definition, Role},
        collision::CollisionWorld,
    };
    let scene = if field {
        42
    } else {
        world_core::campaign::SOUTHERN_SAN_DORIA
    };
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: if field { 100 } else { 230 },
                entity_slot: if field { 6820 } else { 6950 },
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: if field {
                    0x01064007
                } else {
                    world_core::beastmaster_gear::SUPPLIER
                },
                source_row: 128,
                name: if field {
                    "Hostile Absorb source".into()
                } else {
                    "Valeriano".into()
                },
                home: if field {
                    glam::Vec3::new(14., 0., 0.)
                } else {
                    glam::Vec3::new(0., 0., 2.)
                },
                radius: 0.3,
                height: 1.8,
                role: if field {
                    Role::Hostile
                } else {
                    Role::Interactable
                },
            }],
            glam::Vec3::ZERO,
        )
        .unwrap(),
    );
    let mut host = Authority::new_area(
        CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]),
        glam::Vec2::ZERO,
        scene,
        area.clone(),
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
    .unwrap();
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
pub(crate) fn legacy_vendor() -> Snapshot {
    let mut saved = save::tests::wave_a_sample();
    {
        let portable_data = saved.data_mut();
        portable_data
            .inventory
            .enable_loadout(portable_data.career, portable_data.journey)
    }
    .unwrap();
    if !saved.tactical.enabled() {
        let abilities = saved.tactical.abilities;
        saved.tactical = world_core::tactical::Tactical::start(saved.career).unwrap();
        saved.tactical.abilities = abilities;
    }
    if !saved.tactical.skills.enabled() {
        {
            let portable_data = saved.data_mut();
            portable_data.tactical.adopt_melee(
                portable_data.career,
                [
                    portable_data.sword_study.proficiency(),
                    portable_data.staff_study.proficiency(),
                    portable_data.dagger_study.proficiency(),
                    portable_data.hand_study.proficiency(),
                ],
            )
        }
        .unwrap();
    }
    saved.sword_study = world_core::sword_study::Study::from_skill_projection(
        saved
            .tactical
            .skills
            .raw(world_core::melee_skills::Skill::Sword)
            / 10,
    );
    saved.staff_study = world_core::staff_study::Study::from_skill_projection(
        saved
            .tactical
            .skills
            .raw(world_core::melee_skills::Skill::Staff)
            / 10,
    );
    saved.dagger_study = world_core::dagger_study::Study::from_skill_projection(
        saved
            .tactical
            .skills
            .raw(world_core::melee_skills::Skill::Dagger)
            / 10,
    );
    saved.hand_study = world_core::hand_study::Study::from_skill_projection(
        saved
            .tactical
            .skills
            .raw(world_core::melee_skills::Skill::HandToHand)
            / 10,
    );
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
    let mut money = saved.wallet.prepare().encode();
    money[16..20].copy_from_slice(&100000u32.to_le_bytes());
    saved.wallet = world_core::currency::Wallet::decode(&money).unwrap();
    let host = vendor(saved.clone());
    let mut saved = capture(&host, saved.clone());
    // A retired trusted foundation receipt selects the real predecessor124/108,
    // without acquiring a live pet or enabling any unfinished job.
    {
        let saved = saved.data_mut();
        saved.pets.player_mut().admit(
            world_core::pets::Admission::called(
                world_core::pets::Owner::Player,
                2,
                1,
                saved.zone,
                saved.area_identity,
            )
            .unwrap(),
        )
    }
    .unwrap();
    saved.pets.player_mut().retire();
    saved.validate().unwrap();
    assert_eq!(&saved.encode()[8..12], &124u32.to_le_bytes());
    saved
}
fn beastmaster_start(old: Snapshot) -> Snapshot {
    let mut saved = old.clone();
    {
        let portable_data = saved.data_mut();
        portable_data.inventory.equip(None, portable_data.career)
    };
    let context = ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    let rules = world_core::job_content::rules_for(saved.career).unwrap();
    assert!(saved
        .career
        .change_main(Job::Beastmaster, context, rules)
        .unwrap());
    saved
        .career
        .award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(60)
                .unwrap(),
            rules,
        )
        .unwrap();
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
    saved.health.hp = world_core::resources::caps(saved.career).hp;
    saved.magic.mana = world_core::resources::caps(saved.career).mp;
    saved.validate().unwrap();
    saved
}
#[test]
fn save125_preserves124_prefix_defaults_and_rejects_corrupt_job_append() {
    let old = legacy_vendor();
    let previous = old.encode();
    let mut current = old.clone();
    assert!(current
        .beastmaster_rewards
        .claim(world_core::artifact_chains::Piece::Weapon));
    current.validate().unwrap();
    let bytes = current.encode();
    assert_eq!(&bytes[8..12], &125u32.to_le_bytes());
    assert_eq!(bytes.len(), BEASTMASTER_SIZE);
    assert_eq!(
        bytes.len() - previous.len(),
        world_core::beastmaster::RECORD_SIZE
            + world_core::beastmaster_rewards::RECORD_SIZE
            + world_core::pet_effects::RECORD_SIZE
    );
    assert_eq!(&bytes[..8], &previous[..8]);
    assert_eq!(&bytes[12..PET_SIZE - 8], &previous[12..PET_SIZE - 8]);
    assert_eq!(Snapshot::decode(&bytes).unwrap(), current.clone());
    assert_eq!(Snapshot::decode(&previous).unwrap(), old.clone());
    assert!(!Snapshot::decode(&previous).unwrap().beastmaster.used());
    assert!(!Snapshot::decode(&previous)
        .unwrap()
        .beastmaster_rewards
        .used());
    assert!(std::panic::catch_unwind(|| current.encode_extended(124)).is_err());
    for at in [
        PET_SIZE - 8,
        PET_SIZE + 8,
        BEASTMASTER_STATE_SIZE - 8,
        BEASTMASTER_STATE_SIZE + 8,
        BEASTMASTER_SIZE - 9,
    ] {
        let mut bad = bytes.clone();
        bad[at] ^= 0x80;
        let end = bad.len() - 8;
        let hash = save::fingerprint(&bad[..end]);
        bad[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&bad).is_err(), "corrupt BST append {at}");
    }
}
fn paid_ready() -> (Snapshot, Snapshot) {
    let old = legacy_vendor();
    let start = beastmaster_start(old.clone());
    let mut host = vendor(start.clone());
    let gil = host.state().wallet.gil();
    assert!(send(
        &mut host,
        Command::BuyBeastmasterSupply(Item::FishOilBroth)
    ));
    assert_eq!(
        host.state().wallet.gil(),
        gil - world_core::beastmaster_gear::supply(Item::FishOilBroth)
            .unwrap()
            .price
    );
    assert!(send(
        &mut host,
        Command::EquipSlot {
            slot: Slot::Ammo,
            item: Some(Item::FishOilBroth)
        }
    ));
    assert!(send(
        &mut host,
        Command::UseBeastmasterAbility(Ability::CallBeast)
    ));
    assert_eq!(host.state().inventory.count(Item::FishOilBroth), 0);
    assert_eq!(host.state().inventory.equipped(Slot::Ammo), None);
    host.advance(1. / 60.).unwrap();
    assert!(host.state().pets.player().placed());
    let mut cp = host.checkpoint();
    assert_eq!(cp.pets.player_mut().grant_tp(1000), 1000);
    cp.pets.player_mut().receive_damage(23);
    host.restore(cp.clone()).unwrap();
    assert!(send(
        &mut host,
        Command::UseBeastmasterReady(MoveId::BubbleCurtain)
    ));
    assert_eq!(host.state().pets.player().tp(), 0);
    assert_eq!(host.state().beastmaster.charges(), 2);
    assert!(host.state().beastmaster.payment().is_some());
    assert!(host.state().pets.player().pending().is_some());
    for _ in 0..5 {
        host.advance(1. / 60.).unwrap();
    }
    let paid = capture(&host, start.clone());
    paid.validate().unwrap();
    (old.clone(), paid.clone())
}
#[test]
fn actual_paid_jug_and_ready_disk_continue_resolve_once_without_refilling_food_tp_or_charges() {
    let (_, paid) = paid_ready();
    let root = temporary("ready125");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    assert_eq!(store.read().unwrap(), paid);
    let mut a = vendor(paid.clone());
    let mut b = vendor(store.read().unwrap());
    for _ in 0..40 {
        a.advance(1. / 60.).unwrap();
        b.advance(1. / 60.).unwrap();
    }
    let resolved = capture(&b, paid.clone());
    assert_eq!(resolved.clone(), capture(&a, paid.clone()));
    assert!(resolved.beastmaster.payment().is_none());
    assert!(resolved.pets.player().pending().is_none());
    assert!(resolved.beastmaster.pet_magic_percent() < paid.beastmaster.pet_magic_percent());
    assert_eq!(resolved.pets.player().tp(), 0);
    assert_eq!(resolved.beastmaster.charges(), 2);
    assert_eq!(resolved.inventory.count(Item::FishOilBroth), 0);
    assert_eq!(resolved.wallet, paid.wallet);
    assert!(
        resolved.beastmaster.recast(Ability::CallBeast)
            < paid.beastmaster.recast(Ability::CallBeast)
    );
    let before = b.checkpoint();
    assert!(!send(
        &mut b,
        Command::UseBeastmasterReady(MoveId::BubbleCurtain)
    ));
    assert_eq!(b.checkpoint(), before.clone());
    store.write(resolved.clone()).unwrap();
    let mut again = vendor(store.read().unwrap());
    for _ in 0..40 {
        again.advance(1. / 60.).unwrap();
    }
    assert!(again.state().beastmaster.payment().is_none());
    assert_eq!(again.state().beastmaster.charges(), 2);
    assert_eq!(again.state().pets.player().tp(), 0);
    let good = fs::read(&store.path).unwrap();
    let mut bad = good.clone();
    bad[BEASTMASTER_STATE_SIZE + 40] ^= 0x80;
    let end = bad.len() - 8;
    let hash = save::fingerprint(&bad[..end]);
    bad[end..].copy_from_slice(&hash.to_le_bytes());
    fs::write(&store.path, &bad).unwrap();
    assert!(store.read().is_err());
    assert_eq!(fs::read(&store.path).unwrap(), bad);
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn journal109_pending_ready_travel_keeps_paid_charges_tp_recast_and_single_pet_generation() {
    let (old, paid) = paid_ready();
    let profile = Profile::new("Beastmaster".into()).unwrap();
    let first = Journal::new(&profile, old).unwrap();
    let next = first.checkpoint(paid.clone()).unwrap();
    let root = temporary("journal109");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &first).unwrap();
    let previous = fs::read(store.path()).unwrap();
    assert_eq!(&previous[8..12], &108u32.to_le_bytes());
    store.commit(Some(first.revision()), &next).unwrap();
    assert_eq!(
        &fs::read(store.path()).unwrap()[8..12],
        &109u32.to_le_bytes()
    );
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        save::fingerprint(&previous)
    ));
    assert_eq!(fs::read(backup).unwrap(), previous);
    let destination = save::tests::wave_a_sample();
    assert_ne!(destination.zone, paid.zone);
    let arrived = next.arrive(paid.clone(), destination.clone()).unwrap();
    assert_eq!(arrived.beastmaster.charges(), paid.beastmaster.charges());
    assert_eq!(
        arrived.beastmaster.recast(Ability::CallBeast),
        paid.beastmaster.recast(Ability::CallBeast)
    );
    assert!(arrived.beastmaster.payment().is_none());
    assert!(arrived.pets.player().pending().is_none());
    assert!(!arrived.pets.player().placed());
    assert_eq!(arrived.pets.player().tp(), 0);
    assert_eq!(arrived.pets.player().hp(), paid.pets.player().hp());
    assert_eq!(
        arrived.pets.player().generation(),
        paid.pets.player().generation()
    );
    assert_eq!(arrived.inventory.count(Item::FishOilBroth), 0);
    let traveled = next.travel(paid.clone(), arrived.clone()).unwrap();
    store.commit(Some(next.revision()), &traveled).unwrap();
    assert_eq!(store.load().unwrap().unwrap(), traveled);
    let returned = traveled.arrive(arrived.clone(), paid.clone()).unwrap();
    assert_eq!(returned.beastmaster, arrived.beastmaster);
    assert_eq!(returned.pets, arrived.pets);
    assert_eq!(returned.wallet, paid.wallet);
    let before = fs::read(store.path()).unwrap();
    let mut unsafe_source = arrived;
    unsafe_source.health.hp = 0;
    assert!(traveled.arrive(unsafe_source, paid).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), before);
    assert!(world_core::job_access::enabled(Job::Bard));
    fs::remove_dir_all(root).unwrap();
}

fn completed_pet_absorb() -> (Authority, Snapshot) {
    use world_core::{
        dark_magic::Spell,
        pets::{Admission, Owner},
        practice::{Opponent, Round},
    };
    let mut saved = legacy_vendor();
    {
        let portable_data = saved.data_mut();
        portable_data.inventory.equip(None, portable_data.career)
    };
    let context = ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    let rules = world_core::job_content::rules_for(saved.career).unwrap();
    saved
        .career
        .change_main(Job::DarkKnight, context, rules)
        .unwrap();
    saved.career.select_support(None, context).unwrap();
    saved
        .career
        .award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(50)
                .unwrap(),
            rules,
        )
        .unwrap();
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
    saved.health.hp = world_core::resources::caps(saved.career).hp;
    saved.magic.mana = world_core::resources::caps(saved.career).mp;
    let mut host = source_authority(saved.clone(), true);
    let mut cp = host.checkpoint();
    assert!(cp.inventory.add(Spell::AbsorbStr.scroll_item(), 1));
    host.restore(cp.clone()).unwrap();
    assert!(send(&mut host, Command::LearnDarkScroll(Spell::AbsorbStr)));
    let initial = crate::snapshot_checkpoint(
        &(host.checkpoint()),
        42,
        crate::saved_camera(&(saved.clone())),
    );
    initial.validate().unwrap();

    let owner = 0x01064007;
    let mut cp = host.checkpoint();
    let round = Round::for_career(Opponent::Area(owner), cp.health.hp, cp.career).unwrap();
    let level = round
        .enemy_reference()
        .and_then(|reference| {
            world_core::enemies::builtin()
                .ok()?
                .resolve(reference)
                .ok()
                .map(|definition| definition.level)
        })
        .unwrap_or(1);
    cp.practice = Some(round);
    cp.area_motion = world_core::area_motion::Motion::from_population(
        host.state().area.as_ref().unwrap(),
        &cp.area_combat,
        cp.practice,
    );
    {
        let cp = cp.data_mut();
        cp.pets.hostile_mut().admit(
            Admission::called(Owner::Hostile(owner), 4, level, 42, cp.area_identity).unwrap(),
        )
    }
    .unwrap();
    assert!({
        let cp = cp.data_mut();
        cp.pets
            .hostile_mut()
            .place(42, cp.area_identity, glam::Vec3::new(12., 0., 0.), 0.)
    });
    host.restore(cp.clone()).unwrap();
    let generation = host.state().pets.hostile().generation();
    assert!(send(
        &mut host,
        Command::SelectHostilePet { owner, generation }
    ));
    let baseline = host.checkpoint();
    let mut stream = baseline.tactical.skills;
    for _ in 0..128 {
        let mut candidate = baseline.clone();
        candidate.tactical.skills = stream;
        host.restore(candidate.clone()).unwrap();
        // Target selection is deliberately transient and is cleared by Continue.
        assert!(send(
            &mut host,
            Command::SelectHostilePet { owner, generation }
        ));
        assert!(send(&mut host, Command::CastDark(Spell::AbsorbStr)));
        assert_eq!(
            host.state().dark_magic.cast_pet_target(),
            Some((owner, generation))
        );
        assert!(host
            .state()
            .pets
            .cast_bindings()
            .any(|binding| binding.spell == Spell::AbsorbStr as u16
                && binding.recipient
                    == world_core::pets::Recipient::HostilePet { owner, generation }));
        assert_eq!(
            host.state().magic.mana,
            baseline.magic.mana - Spell::AbsorbStr.definition().mp
        );
        for _ in 0..Spell::AbsorbStr.definition().cast_ticks {
            host.advance(1. / 60.).unwrap();
        }
        if host.state().dark_magic.transfer_pet_source().is_some() {
            assert!(host.state().dark_magic.cast().is_none());
            assert!(
                host.state()
                    .dark_magic
                    .stat_bonus(world_core::dark_magic::Stat::Strength)
                    > 0
            );
            assert!(
                host.state()
                    .pets
                    .hostile()
                    .stat_penalty(world_core::dark_magic::Stat::Strength)
                    > 0
            );
            return (host, initial.clone());
        }
        stream.roll(100);
    }
    panic!(
        "actual paid typed Absorb never landed: cast={:?}, hp={}, pet={:?}, recent={:?}",
        host.state().dark_magic.cast(),
        host.state().health.hp,
        host.state().pets.hostile(),
        host.state()
            .battle
            .entries()
            .iter()
            .rev()
            .take(8)
            .collect::<Vec<_>>()
    );
}

#[test]
fn completed_typed_absorb_prepared_departure_and_travel_clear_only_orphaned_transfer_without_refunds(
) {
    use world_core::dark_magic::{Spell, Stat};
    let (mut host, initial) = completed_pet_absorb();
    // The fight ends at the home range, which this small floor holds.
    host.set_chase_range(0.);
    let completed = host.checkpoint();
    assert!(completed.dark_magic.transfer_pet_source().is_some());
    // Disengage stops the master's swings, while the owner encounter remains
    // active. Preparation must already reconcile the candidate's retired pet.
    let _ = send(&mut host, Command::Disengage);
    assert!(host.state().auto_attack.is_none());
    assert!(host.state().practice.unwrap().player_swing.is_none());
    let live = host.checkpoint();
    let prepared = host.pet_departure_checkpoint().unwrap();
    assert_eq!(
        host.checkpoint(),
        live.clone(),
        "preparation is candidate-only"
    );
    assert!(prepared.dark_magic.transfer_pet_source().is_none());
    assert_eq!(prepared.dark_magic.stat_bonus(Stat::Strength), 0);
    assert!(!prepared.pets.hostile().present());
    assert_eq!(prepared.magic.mana, completed.magic.mana);
    assert_eq!(
        prepared.dark_magic.recast(Spell::AbsorbStr),
        completed.dark_magic.recast(Spell::AbsorbStr)
    );
    assert!(live.practice.unwrap().active());
    // Finish the actual encounter through its native home leash before travel.
    assert!(send(
        &mut host,
        Command::Input {
            movement: glam::Vec2::new(0., -1.),
            yaw: 0.
        }
    ));
    for _ in 0..120 {
        host.advance(1. / 60.).unwrap();
        if host.state().practice.is_some_and(|round| !round.active()) {
            break;
        }
    }
    host.expire_movement();
    assert_eq!(
        host.state().practice.unwrap().outcome,
        world_core::practice::Outcome::Stopped
    );
    let live = host.checkpoint();
    let prepared = host.pet_departure_checkpoint().unwrap();
    assert_eq!(host.checkpoint(), live.clone());
    assert_eq!(prepared.magic.mana, completed.magic.mana);
    let paid_recast = live.dark_magic.recast(Spell::AbsorbStr);
    assert!(paid_recast > 0 && paid_recast <= completed.dark_magic.recast(Spell::AbsorbStr));
    assert!(prepared.dark_magic.transfer_pet_source().is_none());
    let departure =
        crate::snapshot_checkpoint(&(prepared), initial.zone, crate::saved_camera(&(initial)));
    departure.validate().unwrap();
    let departure = Snapshot::decode(&departure.encode()).unwrap();
    assert_eq!(host.checkpoint(), live.clone());

    let profile = Profile::new("CompletedPetAbsorb".into()).unwrap();
    let first = Journal::new(&profile, initial).unwrap();
    let staged = first.checkpoint(departure.clone()).unwrap();
    let root = temporary("completed-absorb-travel");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &first).unwrap();
    store.commit(Some(first.revision()), &staged).unwrap();
    let destination = legacy_vendor();
    let before = fs::read(store.path()).unwrap();
    let mut invalid_destination = destination.clone();
    invalid_destination.position[0] = f32::NAN;
    assert!(staged
        .arrive(departure.clone(), invalid_destination.clone())
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), before);
    assert_eq!(host.checkpoint(), live.clone());

    let arrival = staged
        .arrive(departure.clone(), destination.clone())
        .unwrap();
    let transaction = staged.travel(departure.clone(), arrival).unwrap();
    // Commit a real competing revision, then attempt the already-prepared
    // travel CAS. A stale transaction cannot mutate disk or live authority.
    let competing = staged.checkpoint(departure.clone()).unwrap();
    store.commit(Some(staged.revision()), &competing).unwrap();
    let before_cas = fs::read(store.path()).unwrap();
    assert!(store.commit(Some(staged.revision()), &transaction).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), before_cas);
    assert_eq!(host.checkpoint(), live.clone());

    let current = store.load().unwrap().unwrap();
    let arrival = current
        .arrive(departure.clone(), destination.clone())
        .unwrap();
    let transaction = current.travel(departure.clone(), arrival).unwrap();
    store
        .commit(Some(current.revision()), &transaction)
        .unwrap();
    let arrived = store.load().unwrap().unwrap().active();
    assert!(arrived.dark_magic.transfer_pet_source().is_none());
    assert_eq!(arrived.dark_magic.stat_bonus(Stat::Strength), 0);
    assert!(!arrived.pets.hostile().present());
    assert_eq!(arrived.magic.mana, completed.magic.mana);
    assert_eq!(arrived.dark_magic.recast(Spell::AbsorbStr), paid_recast);
    assert_eq!(vendor(arrived).state().magic.mana, completed.magic.mana);
    fs::remove_dir_all(root).unwrap();
}
