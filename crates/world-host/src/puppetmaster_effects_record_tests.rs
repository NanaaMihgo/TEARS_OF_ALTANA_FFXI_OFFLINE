//! Independent PAE129/113 evidence. These private persistence fixtures never
//! admit the unfinished Puppetmaster job or establish earned acceptance.
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, PUPPETMASTER_EFFECTS_SIZE, PUPPETMASTER_SIZE},
};
use std::{
    fs,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use world_core::{
    artifact_chains::Piece,
    authority::{Authority, Command, Request},
    inventory::Item,
    jobs::{Career, Job},
    loadout::Slot,
    pets::{Admission, Owner},
    puppetmaster::{self as pup, Ability},
    puppetmaster_effects as effects,
    puppetmaster_rewards::{self as rewards, Component},
};

static NEXT: AtomicU64 = AtomicU64::new(0);
fn temporary(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "ffxi-pae-{label}-{}-{}",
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
        camera.zone,
        crate::saved_camera(&(camera.clone())),
    )
}
fn step(host: &mut Authority, ticks: usize) {
    for _ in 0..ticks {
        host.advance(1. / 60.).unwrap();
    }
}
fn rehash(bytes: &mut [u8]) {
    let end = bytes.len() - 8;
    let hash = save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&hash.to_le_bytes());
}
fn old128() -> Snapshot {
    let mut saved = crate::beastmaster_record_tests::legacy_vendor();
    assert!(saved.beastmaster_rewards.claim(Piece::Weapon));
    assert!(saved.dragoon_rewards.claim(Piece::Weapon));
    assert!(saved.summoner_rewards.claim(Piece::Weapon));
    assert!(saved
        .puppetmaster_rewards
        .acquire_component(Component::Starter)
        .unwrap());
    saved.validate().unwrap();
    assert_eq!(&saved.encode()[8..12], &128u32.to_le_bytes());
    saved
}
fn explicit129(saved: Snapshot) -> Vec<u8> {
    let mut bytes = saved.encode();
    assert_eq!(bytes.len(), PUPPETMASTER_SIZE);
    bytes.truncate(bytes.len() - 8);
    bytes.extend(effects::Field::default().encode());
    bytes.extend([0; 8]);
    bytes[8..12].copy_from_slice(&129u32.to_le_bytes());
    rehash(&mut bytes);
    bytes
}
fn at_level(mut saved: Snapshot, level: u8, puppetmaster: bool) -> Snapshot {
    for slot in Slot::ALL {
        if saved.inventory.equipped(slot).is_some() {
            assert!({
                let portable_data = saved.data_mut();
                portable_data
                    .inventory
                    .equip_slot(slot, None, portable_data.career)
            });
        }
    }
    let rules = world_core::job_content::rules_for(saved.career).unwrap();
    if puppetmaster {
        let roster = saved.career.encode_roster_xp();
        let mut bytes = saved.career.encode(rules).unwrap();
        bytes[4] = Job::Puppetmaster as u8;
        saved.career = Career::decode(&bytes, rules).unwrap();
        saved.career.restore_roster_xp(&roster).unwrap();
    }
    saved
        .career
        .award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(level)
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
        portable_data.dark_knight.reconcile(
            portable_data.career,
            true,
            portable_data.dark_knight_rewards.merits(),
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
fn station(saved: Snapshot) -> Authority {
    use world_core::area::{Actor, Binding, Definition, Role};
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: world_core::campaign::SOUTHERN_SAN_DORIA,
                area_ordinal: 230,
                entity_slot: 6950,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: world_core::puppetmaster_gear::STATION,
                source_row: 128,
                name: "Endracion".into(),
                role: Role::Interactable,
                home: glam::Vec3::new(0., 0., 2.),
                radius: 0.3,
                height: 1.8,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap(),
    );
    let mut host = Authority::new_area(
        world_core::collision::CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]),
        glam::Vec2::ZERO,
        saved.zone,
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
    cp.area_identity = area.identity();
    cp.area_combat = world_core::area_combat::Population::new(&area);
    cp.area_motion = world_core::area_motion::Motion::from_population(&area, &cp.area_combat, None);
    cp.steal_claims = if cp.steal.enabled() {
        world_core::steal::Claims::new(&area)
    } else {
        Default::default()
    };
    cp.practice = None;
    cp.position = glam::Vec3::ZERO;
    host.restore(cp.clone()).unwrap();
    host
}

#[test]
fn puppetmaster_effects_frozen_r1_identity_tables_actions_and_all_profiles_remain_exact() {
    assert_eq!(pup::RECORD_SIZE, 1024);
    assert_eq!(rewards::RECORD_SIZE, 128);
    assert_eq!(pup::identity(), 0x8310_3eda_baaf_2a55);
    assert_eq!(rewards::identity(), 0xe99a_992c_20c0_14d7);
    assert_eq!(
        world_core::area::fingerprint(pup::SOURCE.as_bytes()),
        0xac1c_d577_0a48_5cd3
    );
    assert_eq!(
        world_core::area::fingerprint(rewards::MERIT_SOURCE.as_bytes()),
        0x9fdb_1a6f_64e0_0347
    );
    assert_eq!(pup::Action::ALL.len(), 40);
    assert!(pup::Action::decode(466).is_none());
    let legacy = world_core::pets::profile(5).unwrap().reference;
    assert_eq!(legacy.revision, 1);
    assert_eq!(
        legacy.fingerprint,
        world_core::area::fingerprint(b"profile 5 1 Harlequin automaton 100 8 50 3 6 240")
    );
    for id in 38..=61 {
        let row = format!(
            "PUP-envelope1:{id}:{}:{}:hp300+30:mp200+15:damage10:cycle240:authored",
            (id - 38) % 6,
            (id - 38) / 6
        );
        let reference = world_core::pets::profile(id).unwrap().reference;
        assert_eq!(reference.revision, 1);
        assert_eq!(
            reference.fingerprint,
            world_core::area::fingerprint(row.as_bytes())
        );
    }
}

#[test]
fn puppetmaster_effects_old128_and_empty129_disk_and_journal112_never_adopt() {
    let old = old128();
    let original = old.encode();
    let root = temporary("unadopted");
    let store = SaveStore::new(&root, old.zone);
    store.write(old.clone()).unwrap();
    assert_eq!(fs::read(&store.path).unwrap(), original);
    let restored = store.read().unwrap();
    assert_eq!(restored, old.clone());
    assert_eq!(restored.encode(), original);
    assert!(!restored.puppetmaster_effects.used());
    let explicit = explicit129(old.clone());
    assert_eq!(explicit.len(), PUPPETMASTER_EFFECTS_SIZE);
    assert_eq!(&explicit[..8], &original[..8]);
    assert_eq!(
        &explicit[12..PUPPETMASTER_SIZE - 8],
        &original[12..PUPPETMASTER_SIZE - 8]
    );
    fs::write(&store.path, explicit).unwrap();
    let continued = store.read().unwrap();
    assert_eq!(continued, old.clone());
    store.write(continued).unwrap();
    assert_eq!(store.read().unwrap(), old.clone());
    assert_eq!(fs::read(&store.path).unwrap(), original);
    let profile = Profile::new("PaeOld".into()).unwrap();
    let journal_store = Store::new(&root, &profile).unwrap();
    journal_store
        .commit(None, &Journal::new(&profile, old.clone()).unwrap())
        .unwrap();
    let journal_bytes = fs::read(journal_store.path()).unwrap();
    assert_eq!(&journal_bytes[8..12], &112u32.to_le_bytes());
    let journal = journal_store.load().unwrap().unwrap();
    assert_eq!(journal.active(), old.clone());
    journal_store
        .commit(
            Some(journal.revision()),
            &journal.checkpoint(old.clone()).unwrap(),
        )
        .unwrap();
    assert_eq!(journal_store.load().unwrap().unwrap().active(), old.clone());
    assert!(world_core::job_access::capabilities(Job::Puppetmaster).complete());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_effects_legacy_profile5_remains_injured_unadopted_and_uses_generic_combat() {
    let mut old = at_level(old128(), 15, true);
    old.puppetmaster_rewards = Default::default();
    {
        let old = old.data_mut();
        old.pets
            .player_mut()
            .admit(Admission::called(Owner::Player, 5, 1, old.zone, old.area_identity).unwrap())
    }
    .unwrap();
    assert_eq!(old.pets.player_mut().receive_damage(17), 17);
    assert!(old.pets.player_mut().spend_mp(9));
    assert!(old.pets.player_mut().pay_clock(0, 431));
    old.validate().unwrap();
    let bytes = old.encode();
    assert_eq!(&bytes[8..12], &127u32.to_le_bytes());
    let root = temporary("profile5");
    let store = SaveStore::new(&root, old.zone);
    store.write(old.clone()).unwrap();
    let mut host = crate::beastmaster_record_tests::source_authority(store.read().unwrap(), false);
    assert_eq!(host.state().pets, old.pets);
    assert_eq!(host.state().puppetmaster, Default::default());
    assert!(!host.state().puppetmaster_effects.adopted());
    step(&mut host, 1);
    assert!(host.state().pets.player().present());
    assert_eq!(host.state().pets.player().hp(), old.pets.player().hp());
    assert_eq!(host.state().pets.player().mp(), old.pets.player().mp());
    assert_eq!(host.state().pets.player().recast(0), 430);
    let continued = capture(&host, old.clone());
    store.write(continued.clone()).unwrap();
    assert_eq!(store.read().unwrap(), continued.clone());
    assert!(!continued.puppetmaster_effects.adopted());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_effects_new_paid_starter_adopts_atomically_only_after_payment() {
    let mut saved = at_level(old128(), 30, false);
    saved.puppetmaster_rewards = Default::default();
    let mut money = saved.wallet.encode();
    money[16..20].copy_from_slice(&999u32.to_le_bytes());
    saved.wallet = world_core::currency::Wallet::decode(&money).unwrap();
    let mut host = station(saved.clone());
    let before = host.checkpoint();
    assert!(!send(
        &mut host,
        Command::AcquirePuppetmasterComponent(Component::Starter)
    ));
    assert_eq!(host.checkpoint(), before.clone());
    let mut funded = capture(&host, saved.clone());
    let mut money = funded.wallet.encode();
    money[16..20].copy_from_slice(&10000u32.to_le_bytes());
    funded.wallet = world_core::currency::Wallet::decode(&money).unwrap();
    host = station(funded.clone());
    assert!(send(
        &mut host,
        Command::AcquirePuppetmasterComponent(Component::Starter)
    ));
    let paid = capture(&host, funded.clone());
    assert!(paid.puppetmaster_effects.adopted());
    assert!(paid.puppetmaster_rewards.starter_earned());
    assert_eq!(paid.wallet.gil(), 9000);
    assert_eq!(paid.inventory.count(Item::decode(17859).unwrap()), 1);
    assert_eq!(paid.health, funded.health);
    assert_eq!(paid.magic, funded.magic);
    assert_eq!(paid.career, funded.career);
    assert_eq!(paid.pets, funded.pets);
    let before = host.checkpoint();
    assert!(!send(
        &mut host,
        Command::AcquirePuppetmasterComponent(Component::Starter)
    ));
    assert_eq!(host.checkpoint(), before.clone());
    assert!(paid.puppetmaster_triggers.adopted());
    assert_eq!(&paid.encode()[8..12], &134u32.to_le_bytes());
    assert!(paid.puppetmaster_toolkit.adopted());
    assert!(paid.puppetmaster_damage.adopted());
    assert!(paid.puppetmaster_circuits.adopted());
    assert!(paid.puppetmaster_feedback.adopted());
}

#[test]
fn puppetmaster_effects_explicit_old_starter_adoption_changes_only_the_policy_and_never_refills() {
    let mut saved = old128();
    saved.health.hp -= 1;
    if saved.magic.mana > 0 {
        saved.magic.mana -= 1;
    }
    let mut host = station(saved.clone());
    let old = capture(&host, saved.clone());
    assert_eq!(host.state().puppetmaster_mechanics_blocker(), None);
    assert!(send(&mut host, Command::AdoptPuppetmasterMechanics));
    let adopted = capture(&host, old.clone());
    let mut expected = old.clone();
    assert!(expected.puppetmaster_effects.adopt());
    assert_eq!(adopted.clone(), expected.clone());
    let bytes = adopted.encode();
    let previous = old.encode();
    assert_eq!(bytes.len(), PUPPETMASTER_EFFECTS_SIZE);
    assert_eq!(bytes.len() - previous.len(), 1024);
    assert_eq!(
        &bytes[12..PUPPETMASTER_SIZE - 8],
        &previous[12..PUPPETMASTER_SIZE - 8]
    );
    assert!(std::panic::catch_unwind(|| adopted.encode_extended(128)).is_err());
    let before = host.checkpoint();
    assert!(!send(&mut host, Command::AdoptPuppetmasterMechanics));
    assert_eq!(host.checkpoint(), before.clone());
    let root = temporary("quiet-adoption");
    let store = SaveStore::new(&root, adopted.zone);
    store.write(adopted.clone()).unwrap();
    let first = store.read().unwrap();
    assert_eq!(first, adopted.clone());
    store.write(first).unwrap();
    assert_eq!(store.read().unwrap(), adopted.clone());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_effects_inner_header_reserved_tail_and_lossy_version_forgery_are_rejected() {
    let bytes = explicit129(old128());
    let offset = PUPPETMASTER_SIZE - 8;
    for at in [offset, offset + 4, offset + 8, offset + 1023] {
        let mut forged = bytes.clone();
        forged[at] ^= 0x80;
        rehash(&mut forged);
        assert!(Snapshot::decode(&forged).is_err(), "forged PAE byte {at}");
    }
    let mut downgraded = bytes.clone();
    downgraded[8..12].copy_from_slice(&128u32.to_le_bytes());
    rehash(&mut downgraded);
    assert!(Snapshot::decode(&downgraded).is_err());
    assert!(Snapshot::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut oversized = bytes.clone();
    oversized.push(0);
    assert!(Snapshot::decode(&oversized).is_err());
}

fn deployed(attachments: &[u16], maneuver: Ability) -> Authority {
    let mut saved = at_level(old128(), 15, true);
    assert!(saved.puppetmaster_effects.adopt());
    for (slot, &id) in attachments.iter().enumerate() {
        assert!(saved.puppetmaster_rewards.learn_attachment(id).unwrap());
        assert!({
            let portable_data = saved.data_mut();
            portable_data.puppetmaster.equip_attachment(
                slot as u8,
                id,
                portable_data.puppetmaster_rewards.owned_attachments(),
                false,
            )
        }
        .unwrap());
    }
    let animator = Item::decode(17859).unwrap();
    assert!(saved.inventory.add(animator, 1));
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .inventory
            .equip_slot(Slot::Range, Some(animator), portable_data.career)
    });
    let mut host = station(saved.clone());
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    let mut saved = capture(&host, saved.clone());
    saved.pets.arrive();
    saved.puppetmaster.arrive();
    saved.puppetmaster_effects.arrive();
    saved.zone = 42;
    host = crate::beastmaster_record_tests::source_authority(saved.clone(), true);
    let mut cp = host.checkpoint();
    let enemy = 0x01064007;
    cp.practice = Some(
        world_core::practice::Round::for_career(
            world_core::practice::Opponent::Area(enemy),
            cp.health.hp,
            cp.career,
        )
        .unwrap(),
    );
    cp.area_motion = world_core::area_motion::Motion::from_population(
        host.state().area.as_ref().unwrap(),
        &cp.area_combat,
        cp.practice,
    );
    assert!({
        let cp = cp.data_mut();
        cp.pets
            .player_mut()
            .place(42, cp.area_identity, glam::Vec3::X, 0.)
    });
    // Manual fixture placement mirrors the ordinary lifecycle reconciliation.
    {
        let portable_data = cp.data_mut();
        portable_data.puppetmaster_effects.player.bind(
            portable_data.pets.player(),
            portable_data.puppetmaster.assembly(),
        )
    };
    host.restore(cp.clone()).unwrap();
    assert!(send(&mut host, Command::SelectTarget(Some(enemy))));
    assert!(send(&mut host, Command::UsePuppetmasterAbility(maneuver)));
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Deploy)
    ));
    host
}

#[test]
fn puppetmaster_effects_consumed_ice_nuke_keeps_paid_bonus_and_exact_payment_through_two_continues()
{
    let mut host = deployed(&[2410, 2353], Ability::IceManeuver);
    let mp = host.state().pets.player().mp();
    for _ in 0..8 {
        step(&mut host, 1);
        if host.state().puppetmaster.player.pending.is_some() {
            break;
        }
    }
    let paid =
        crate::snapshot_checkpoint(&(host.checkpoint()), 42, crate::saved_camera(&(old128())));
    let receipt = paid
        .puppetmaster
        .player
        .pending
        .expect("actual autonomous spell admission");
    let augment = paid
        .puppetmaster_effects
        .player
        .augment
        .expect("captured paid Ice Maker context");
    assert_eq!(receipt.action, pup::Action::Blizzard);
    assert_eq!(augment.action, receipt.action as u16);
    assert_eq!(augment.ice, 1);
    assert_eq!(augment.optic, 2);
    assert_eq!(augment.mp, receipt.mp);
    assert!(receipt.mp > receipt.action.mp());
    assert_eq!(paid.pets.player().mp(), mp - receipt.mp);
    assert_eq!(paid.puppetmaster.player.stacks(1), 0);
    let root = temporary("paid-ice");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    assert_eq!(store.read().unwrap(), paid.clone());
    let mut direct = crate::beastmaster_record_tests::source_authority(paid.clone(), true);
    let mut continued =
        crate::beastmaster_record_tests::source_authority(store.read().unwrap(), true);
    let frames = usize::from(paid.pets.player().pending().unwrap().remaining);
    step(&mut direct, frames);
    step(&mut continued, frames);
    let completed = capture(&continued, paid.clone());
    assert_eq!(completed.clone(), capture(&direct, paid.clone()));
    assert!(completed.puppetmaster.player.pending.is_none());
    assert!(completed.puppetmaster_effects.player.augment.is_none());
    assert_eq!(completed.puppetmaster.player.stacks(1), 0);
    assert_eq!(completed.pets.player().mp(), paid.pets.player().mp());
    assert_eq!(completed.inventory, paid.inventory);
    assert_eq!(completed.wallet, paid.wallet);
    store.write(completed.clone()).unwrap();
    let mut second = crate::beastmaster_record_tests::source_authority(store.read().unwrap(), true);
    step(&mut second, 3);
    assert!(second.state().puppetmaster.player.pending.is_none());
    assert!(second.state().puppetmaster_effects.player.augment.is_none());
    assert_eq!(
        second.state().pets.player().mp(),
        completed.pets.player().mp()
    );
    assert_eq!(second.state().puppetmaster.player.stacks(1), 0);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_effects_aligned_pet_job_and_augment_receipts_cannot_forge_free_ice_payment() {
    let mut host = deployed(&[2410, 2353], Ability::IceManeuver);
    for _ in 0..8 {
        step(&mut host, 1);
        if host.state().puppetmaster.player.pending.is_some() {
            break;
        }
    }
    let paid =
        crate::snapshot_checkpoint(&(host.checkpoint()), 42, crate::saved_camera(&(old128())));
    assert!(paid.puppetmaster_effects.player.augment.unwrap().ice > 0);
    let mut forged = paid.clone();
    forged.puppetmaster.player.pending.as_mut().unwrap().mp = 0;
    forged
        .puppetmaster_effects
        .player
        .augment
        .as_mut()
        .unwrap()
        .mp = 0;
    let mut pet_bytes = forged.pets.player().encode();
    pet_bytes[166..168].copy_from_slice(&0u16.to_le_bytes());
    *forged.pets.player_mut() = world_core::pets::State::decode(&pet_bytes).unwrap();
    // Bypass the outer encoder's validator. All three paid records agree, so
    // admission policy must reject the forged cost after checksum verification.
    let mut bytes = paid.encode();
    bytes[crate::save::WAVE_D_SAM_SIZE - 8..crate::save::PET_SIZE - 8]
        .copy_from_slice(&forged.pets.encode());
    bytes[crate::save::SUMMONER_SIZE - 8..crate::save::SUMMONER_SIZE - 8 + 1024]
        .copy_from_slice(&forged.puppetmaster.encode());
    bytes[PUPPETMASTER_SIZE - 8..PUPPETMASTER_EFFECTS_SIZE - 8]
        .copy_from_slice(&forged.puppetmaster_effects.encode());
    rehash(&mut bytes);
    let root = temporary("forged-ice");
    fs::create_dir_all(&root).unwrap();
    let store = SaveStore::new(&root, paid.zone);
    fs::write(&store.path, &bytes).unwrap();
    assert!(store.read().is_err());
    assert_eq!(fs::read(&store.path).unwrap(), bytes);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_effects_actual_replicator_finite_pool_and_paid_clock_continue_without_refresh() {
    let mut host = deployed(&[2411, 2353], Ability::WindManeuver);
    for _ in 0..8 {
        step(&mut host, 1);
        if host.state().puppetmaster_effects.player.pending.is_some() {
            break;
        }
    }
    let paid =
        crate::snapshot_checkpoint(&(host.checkpoint()), 42, crate::saved_camera(&(old128())));
    let receipt = paid
        .puppetmaster_effects
        .player
        .pending
        .expect("actual autonomous Replicator admission");
    assert_eq!(
        paid.pets.player().pending().unwrap().action,
        effects::REPLICATOR
    );
    assert!(paid.puppetmaster.player.pending.is_none());
    assert_eq!(receipt.shadows, 2);
    assert_eq!(paid.puppetmaster_effects.player.shadows, 0);
    assert_eq!(paid.pets.player().pending().unwrap().paid_mp, 0);
    assert_eq!(paid.pets.player().pending().unwrap().paid_tp, 0);
    let root = temporary("finite-pool");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    let mut direct = crate::beastmaster_record_tests::source_authority(paid.clone(), true);
    let mut continued =
        crate::beastmaster_record_tests::source_authority(store.read().unwrap(), true);
    let frames = usize::from(paid.pets.player().pending().unwrap().remaining);
    step(&mut direct, frames);
    step(&mut continued, frames);
    let completed = capture(&continued, paid.clone());
    assert_eq!(completed.clone(), capture(&direct, paid.clone()));
    assert_eq!(completed.puppetmaster_effects.player.shadows, 2);
    assert_eq!(
        completed.puppetmaster_effects.player.shadow_duration,
        effects::EFFECT_DURATION
    );
    assert!(completed.puppetmaster_effects.player.replicator_clock > 0);
    assert!(completed.puppetmaster_effects.player.pending.is_none());
    assert_eq!(completed.pets.player().mp(), paid.pets.player().mp());
    assert_eq!(completed.pets.player().tp(), paid.pets.player().tp());
    store.write(completed.clone()).unwrap();
    let mut second = crate::beastmaster_record_tests::source_authority(store.read().unwrap(), true);
    assert!(send(&mut second, Command::TogglePause));
    let paused = second.checkpoint();
    step(&mut second, 30);
    assert_eq!(second.checkpoint(), paused.clone());
    assert!(send(&mut second, Command::TogglePause));
    step(&mut second, 3);
    assert_eq!(second.state().puppetmaster_effects.player.shadows, 2);
    assert_eq!(
        second.state().puppetmaster_effects.player.shadow_duration,
        effects::EFFECT_DURATION - 3
    );
    assert_eq!(
        second.state().puppetmaster_effects.player.replicator_clock,
        completed.puppetmaster_effects.player.replicator_clock - 3
    );
    assert!(second.state().puppetmaster_effects.player.pending.is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_effects_all_visited_journal113_adoption_backup_cas_retry_and_second_continue_are_atomic(
) {
    let host = station(old128());
    let home = capture(&host, old128());
    let home_area = host.state().area.as_ref().unwrap().as_ref().clone();
    let mut destination = home.clone();
    destination.zone = 42;
    let field_host = crate::beastmaster_record_tests::source_authority(destination.clone(), true);
    let field_area = field_host.state().area.as_ref().unwrap().as_ref().clone();
    let destination = capture(&field_host, destination.clone());
    let areas = [home_area.clone(), field_area];
    let profile = Profile::new("PaeVisits".into()).unwrap();
    let first = Journal::new(&profile, home.clone()).unwrap();
    let arrived = first.arrive(home.clone(), destination.clone()).unwrap();
    let away = first.travel(home.clone(), arrived.clone()).unwrap();
    let returned = away.arrive(arrived.clone(), home.clone()).unwrap();
    let journal = away
        .travel(arrived, returned.clone())
        .unwrap()
        .first_commit();
    assert_eq!(journal.world_count(), 2);
    let root = temporary("journal113");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let original = fs::read(store.path()).unwrap();
    assert_eq!(&original[8..12], &112u32.to_le_bytes());
    assert!(journal
        .adopt_puppetmaster_mechanics_from(returned.clone(), std::slice::from_ref(&home_area))
        .is_err());
    assert!(journal
        .adopt_puppetmaster_mechanics_from(returned.clone(), &[home_area.clone(), home_area])
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), original);
    let candidate = journal
        .adopt_puppetmaster_mechanics_from(returned.clone(), &areas)
        .unwrap()
        .unwrap();
    let competing = journal.checkpoint(returned).unwrap();
    store.commit(Some(journal.revision()), &competing).unwrap();
    let latest_original = fs::read(store.path()).unwrap();
    assert!(store.commit(Some(journal.revision()), &candidate).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), latest_original);
    assert!(store
        .adopt_puppetmaster_mechanics(journal.revision(), &areas)
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), latest_original);
    let current = store.load().unwrap().unwrap();
    assert!(store
        .adopt_puppetmaster_mechanics(current.revision(), &areas)
        .unwrap());
    let upgraded_bytes = fs::read(store.path()).unwrap();
    assert_eq!(&upgraded_bytes[8..12], &113u32.to_le_bytes());
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        current.revision(),
        save::fingerprint(&latest_original)
    ));
    assert_eq!(fs::read(&backup).unwrap(), latest_original);
    let upgraded = store.load().unwrap().unwrap();
    assert_eq!(upgraded.revision(), current.revision() + 1);
    assert_eq!(upgraded.world_count(), current.world_count());
    for (before, after) in current.visited_worlds().zip(upgraded.visited_worlds()) {
        let mut expected = before;
        assert!(expected.puppetmaster_effects.adopt());
        assert_eq!(
            after, expected,
            "adoption may change only the explicit policy flag"
        );
    }
    assert!(!store
        .adopt_puppetmaster_mechanics(upgraded.revision(), &areas)
        .unwrap());
    assert_eq!(fs::read(store.path()).unwrap(), upgraded_bytes);
    assert_eq!(
        fs::read_dir(&root)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
            .count(),
        1
    );
    let active = upgraded.active();
    let mut invalid = destination.clone();
    invalid.position[0] = f32::NAN;
    assert!(upgraded.arrive(active.clone(), invalid.clone()).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), upgraded_bytes);
    let next_world = upgraded
        .arrive(active.clone(), destination.clone())
        .unwrap();
    assert!(next_world.puppetmaster_effects.adopted());
    assert_eq!(next_world.wallet, active.wallet);
    assert_eq!(next_world.inventory, active.inventory);
    assert_eq!(next_world.health, active.health);
    assert_eq!(next_world.magic, active.magic);
    assert_eq!(next_world.puppetmaster, active.puppetmaster);
    let transaction = upgraded.travel(active.clone(), next_world.clone()).unwrap();
    store
        .commit(Some(upgraded.revision()), &transaction)
        .unwrap();
    let second = store.load().unwrap().unwrap();
    assert_eq!(second.active(), next_world);
    assert_eq!(fs::read(&backup).unwrap(), latest_original);
    assert!(world_core::job_access::capabilities(Job::Puppetmaster).complete());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_effects_adopted_optic_resource_caps_validate_before_legacy_strict_limits() {
    let mut saved = at_level(old128(), 15, true);
    assert!(saved.puppetmaster_effects.adopt());
    for (slot, id) in [2262, 2266, 2353].into_iter().enumerate() {
        assert!(saved.puppetmaster_rewards.learn_attachment(id).unwrap());
        assert!({
            let portable_data = saved.data_mut();
            portable_data.puppetmaster.equip_attachment(
                slot as u8,
                id,
                portable_data.puppetmaster_rewards.owned_attachments(),
                false,
            )
        }
        .unwrap());
    }
    let animator = Item::decode(17859).unwrap();
    assert!(saved.inventory.add(animator, 1));
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .inventory
            .equip_slot(Slot::Range, Some(animator), portable_data.career)
    });
    let mut host = station(saved.clone());
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    let mut active = capture(&host, saved.clone());
    let old_caps = {
        let portable_data = active.data_mut();
        portable_data
            .puppetmaster
            .effective_caps(portable_data.pets.player().level())
    };
    assert!(active.pets.player().hp() > old_caps.hp);
    assert!(active.pets.player().mp() > old_caps.mp);
    active.validate().unwrap();
    let root = temporary("optic-caps");
    let store = SaveStore::new(&root, active.zone);
    store.write(active.clone()).unwrap();
    assert_eq!(store.read().unwrap(), active.clone());
    let mut first = station(store.read().unwrap());
    step(&mut first, 1);
    assert_eq!(first.state().pets.player().hp(), active.pets.player().hp());
    assert_eq!(first.state().pets.player().mp(), active.pets.player().mp());
    let continued = capture(&first, active.clone());
    store.write(continued.clone()).unwrap();
    let second = station(store.read().unwrap());
    assert_eq!(
        second.state().pets.player().hp(),
        continued.pets.player().hp()
    );
    assert_eq!(
        second.state().pets.player().mp(),
        continued.pets.player().mp()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_effects_actual_departure_and_journal_travel_keep_live_finite_pool_and_paid_clocks()
{
    let mut host = deployed(&[2411, 2353], Ability::WindManeuver);
    // The fight ends at the home range, which this small floor holds.
    host.set_chase_range(0.);
    for _ in 0..8 {
        step(&mut host, 1);
        if host.state().puppetmaster_effects.player.pending.is_some() {
            break;
        }
    }
    let remaining = usize::from(host.state().pets.player().pending().unwrap().remaining);
    step(&mut host, remaining);
    assert_eq!(host.state().puppetmaster_effects.player.shadows, 2);
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Retrieve)
    ));
    // Retreat through ordinary movement until the real home-leash policy
    // closes the round and records recovery, retaining the paid finite pool.
    assert!(send(
        &mut host,
        Command::Input {
            movement: -glam::Vec2::X,
            yaw: 0.
        }
    ));
    for _ in 0..180 {
        step(&mut host, 1);
        if host.state().practice.is_none_or(|r| !r.active()) {
            break;
        }
    }
    assert!(send(
        &mut host,
        Command::Input {
            movement: glam::Vec2::ZERO,
            yaw: 0.
        }
    ));
    step(&mut host, 1);
    assert!(host.state().practice.is_none_or(|r| !r.active()));
    assert!(host.state().area_combat.remaining(0x01064007).unwrap() > 0);
    assert_eq!(host.state().puppetmaster_effects.player.shadows, 2);
    let before = host.checkpoint();
    let departure = host.pet_departure_checkpoint().unwrap();
    assert_eq!(
        host.checkpoint(),
        before.clone(),
        "travel preparation cannot mutate the live authority"
    );
    assert_eq!(departure.puppetmaster_effects, before.puppetmaster_effects);
    assert!(departure.pets.player().placed());
    host.preflight_restore(departure.clone()).unwrap();
    assert_eq!(host.checkpoint(), before.clone());
    let outgoing = crate::snapshot_checkpoint(&(departure), 42, crate::saved_camera(&(old128())));
    outgoing.validate().unwrap();
    let restored_outgoing =
        crate::beastmaster_record_tests::source_authority(outgoing.clone(), true);
    assert_eq!(
        restored_outgoing.state().puppetmaster_effects,
        before.puppetmaster_effects
    );
    let mut destination = outgoing.clone();
    destination.zone = world_core::campaign::SOUTHERN_SAN_DORIA;
    destination.pets.arrive();
    destination.puppetmaster.arrive();
    destination.puppetmaster_effects.arrive();
    let destination_host = station(destination.clone());
    let destination = capture(&destination_host, destination.clone());
    let profile = Profile::new("PaeLiveTravel".into()).unwrap();
    let first = Journal::new(&profile, outgoing.clone()).unwrap();
    let arrived = first.arrive(outgoing.clone(), destination.clone()).unwrap();
    assert!(!arrived.pets.player().placed());
    assert_eq!(arrived.puppetmaster_effects.player.shadows, 2);
    assert_eq!(
        arrived.puppetmaster_effects.player.shadow_duration,
        before.puppetmaster_effects.player.shadow_duration
    );
    assert_eq!(
        arrived.puppetmaster_effects.player.replicator_clock,
        before.puppetmaster_effects.player.replicator_clock
    );
    assert_eq!(arrived.pets.player().hp(), before.pets.player().hp());
    assert_eq!(arrived.pets.player().mp(), before.pets.player().mp());
    assert_eq!(arrived.pets.player().tp(), before.pets.player().tp());
    assert_eq!(arrived.puppetmaster, before.puppetmaster);
    let root = temporary("live-travel");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &first).unwrap();
    let traveled = first.travel(outgoing.clone(), arrived.clone()).unwrap();
    store.commit(Some(first.revision()), &traveled).unwrap();
    let continued = store.load().unwrap().unwrap();
    assert_eq!(continued.active(), arrived);
    let mut resumed = station(continued.active());
    step(&mut resumed, 1);
    assert_eq!(resumed.state().puppetmaster_effects.player.shadows, 2);
    assert_eq!(
        resumed.state().puppetmaster_effects.player.shadow_duration,
        before.puppetmaster_effects.player.shadow_duration - 1
    );
    assert_eq!(
        resumed.state().puppetmaster_effects.player.replicator_clock,
        before.puppetmaster_effects.player.replicator_clock - 1
    );
    assert!(resumed
        .state()
        .puppetmaster_effects
        .player
        .pending
        .is_none());
    assert!(resumed.state().pets.player().pending().is_none());
    assert_eq!(
        resumed.state().pets.player().mp(),
        before.pets.player().mp()
    );
    let saved = capture(&resumed, arrived);
    let checkpointed = continued.checkpoint(saved.clone()).unwrap();
    store
        .commit(Some(continued.revision()), &checkpointed)
        .unwrap();
    let second = station(store.load().unwrap().unwrap().active());
    assert_eq!(
        second.state().puppetmaster_effects,
        saved.puppetmaster_effects
    );
    assert_eq!(second.state().pets.player().mp(), saved.pets.player().mp());
    assert!(second.state().puppetmaster_effects.player.pending.is_none());
    fs::remove_dir_all(root).unwrap();
}
