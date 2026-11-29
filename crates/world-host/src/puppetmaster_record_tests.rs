//! Independent PUP128/112 compatibility evidence. Private saved-state fixtures
//! do not enable the gated job or establish earned human acceptance.
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, PET_SIZE, SUMMONER_SIZE, WAVE_D_SAM_SIZE},
};
use std::{
    fs,
    sync::atomic::{AtomicU64, Ordering},
};
use world_core::{
    artifact_chains::Piece,
    authority::{Authority, Command, Request},
    inventory::Item,
    jobs::{Career, Job},
    loadout::Slot,
    pets::{Admission, Owner},
    puppetmaster, puppetmaster_rewards,
};

static NEXT: AtomicU64 = AtomicU64::new(0);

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

fn step(host: &mut Authority, ticks: usize) {
    for _ in 0..ticks {
        host.advance(1. / 60.).unwrap();
    }
}

fn capture(host: &Authority, camera: Snapshot) -> Snapshot {
    crate::snapshot_checkpoint(
        &(host.checkpoint()),
        camera.zone,
        crate::saved_camera(&(camera.clone())),
    )
}

fn temporary(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "ffxi-pup-{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

fn old127() -> Snapshot {
    let mut saved = crate::beastmaster_record_tests::legacy_vendor();
    assert!(saved.beastmaster_rewards.claim(Piece::Weapon));
    assert!(saved.dragoon_rewards.claim(Piece::Weapon));
    assert!(saved.summoner_rewards.claim(Piece::Weapon));
    saved.validate().unwrap();
    assert_eq!(&saved.encode()[8..12], &127u32.to_le_bytes());
    saved
}

fn rehash(bytes: &mut [u8]) {
    let end = bytes.len() - 8;
    let checksum = save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&checksum.to_le_bytes());
}

/// Explicit newer wire envelope with empty PUP records: decoding this envelope
/// must not manufacture the earned starter or ownership from its version alone.
fn empty128(saved: Snapshot) -> Vec<u8> {
    let mut bytes = saved.encode();
    assert_eq!(bytes.len(), SUMMONER_SIZE);
    bytes.truncate(bytes.len() - 8);
    bytes.extend(puppetmaster::State::default().encode());
    bytes.extend(puppetmaster_rewards::Book::default().encode());
    bytes.extend([0; 8]);
    bytes[8..12].copy_from_slice(&128u32.to_le_bytes());
    rehash(&mut bytes);
    bytes
}

fn owned128() -> Snapshot {
    let mut saved = old127();
    // Trusted ownership receipt isolates the host codec from the separate paid
    // source tests. This fixture is not evidence of ordinary acquisition.
    assert!(saved
        .puppetmaster_rewards
        .acquire_component(puppetmaster_rewards::Component::Starter)
        .unwrap());
    saved.validate().unwrap();
    saved
}

fn assert_no_pup_grants(saved: Snapshot) {
    assert_eq!(saved.puppetmaster, puppetmaster::State::default());
    assert_eq!(
        saved.puppetmaster_rewards,
        puppetmaster_rewards::Book::default()
    );
    assert!(!saved.puppetmaster_rewards.starter_earned());
    assert_eq!(saved.puppetmaster_rewards.owned_heads(), 0);
    assert_eq!(saved.puppetmaster_rewards.owned_frames(), 0);
    assert_eq!(saved.puppetmaster_rewards.owned_attachments(), 0);
    assert_eq!(saved.puppetmaster_rewards.spent(), 0);
    assert!(!saved.puppetmaster_rewards.three_artifact_quests_complete());
    assert!(!saved.puppetmaster_rewards.quested_weapon_skill());
    for piece in Piece::EVERY {
        assert!(!saved.puppetmaster_rewards.claimed(piece));
    }
}

fn legacy_profile_five() -> Snapshot {
    let mut saved = old127();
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
    // The persistence boundary intentionally permits roster careers independent
    // of ordinary job selection. Build a private pre-PUP saved career through
    // that boundary; never change job_access to make this fixture possible.
    let rules = world_core::job_content::rules_for(saved.career).unwrap();
    let roster = saved.career.encode_roster_xp();
    let mut bytes = saved.career.encode(rules).unwrap();
    bytes[4] = Job::Puppetmaster as u8;
    saved.career = Career::decode(&bytes, rules).unwrap();
    saved.career.restore_roster_xp(&roster).unwrap();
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
    {
        let saved = saved.data_mut();
        saved
            .pets
            .player_mut()
            .admit(Admission::called(Owner::Player, 5, 1, saved.zone, saved.area_identity).unwrap())
    }
    .unwrap();
    assert!({
        let saved = saved.data_mut();
        saved.pets.player_mut().place(
            saved.zone,
            saved.area_identity,
            glam::Vec3::new(1., 0., 0.),
            0.,
        )
    });
    assert_eq!(saved.pets.player_mut().receive_damage(17), 17);
    assert!(saved.pets.player_mut().spend_mp(9));
    assert!(saved.pets.player_mut().pay_clock(0, 431));
    saved.validate().unwrap();
    saved
}

fn paid_repair() -> (Snapshot, Snapshot) {
    let old = old127();
    let mut saved = legacy_profile_five();
    saved.pets.player_mut().retire();
    let rules = world_core::job_content::rules_for(saved.career).unwrap();
    saved
        .career
        .award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(15)
                .unwrap(),
            rules,
        )
        .unwrap();
    {
        let portable_data = saved.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    saved.health.hp = world_core::resources::caps(saved.career).hp;
    saved.magic.mana = world_core::resources::caps(saved.career).mp;
    assert!(saved
        .puppetmaster_rewards
        .acquire_component(puppetmaster_rewards::Component::Starter)
        .unwrap());
    let animator = Item::decode(17859).unwrap();
    let oil = Item::decode(18731).unwrap();
    assert!(saved.inventory.add(animator, 1));
    assert!(saved.inventory.add(oil, 2));
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .inventory
            .equip_slot(Slot::Range, Some(animator), portable_data.career)
    });
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .inventory
            .equip_slot(Slot::Ammo, Some(oil), portable_data.career)
    });
    saved.validate().unwrap();
    let mut host = crate::beastmaster_record_tests::source_authority(saved.clone(), false);
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(puppetmaster::Ability::Activate)
    ));
    assert!(host.state().pets.player().alive());
    // Activate binds the paid PET; normal simulation places it safely before
    // a world-range command. Do not tick the shared restore/replay helper.
    let bound = Box::new(host.checkpoint());
    host.advance(1. / 60.).unwrap();
    let placed = host.state().pets.player();
    let area = host.state().area.as_ref().unwrap();
    assert!(placed.placed());
    assert_eq!(
        (placed.scene(), placed.population()),
        (area.binding().scene, area.identity())
    );
    assert_eq!(placed.generation(), bound.pets.player().generation());
    assert_eq!(
        (placed.hp(), placed.mp(), placed.tp()),
        (
            bound.pets.player().hp(),
            bound.pets.player().mp(),
            bound.pets.player().tp()
        )
    );
    assert_eq!(host.state().inventory.count(oil), 2);
    assert_eq!(host.state().clock.ticks(), bound.clock.ticks() + 1);
    assert_eq!(
        host.state()
            .puppetmaster
            .recast(puppetmaster::Ability::Activate),
        bound.puppetmaster.recast(puppetmaster::Ability::Activate) - 1
    );
    let mut injured = capture(&host, saved.clone());
    assert_eq!(injured.pets.player_mut().receive_damage(50), 50);
    host = crate::beastmaster_record_tests::source_authority(injured.clone(), false);
    let hp = host.state().pets.player().hp();
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(puppetmaster::Ability::Repair)
    ));
    assert_eq!(host.state().inventory.count(oil), 1);
    assert_eq!(
        host.state().pets.player().hp(),
        hp,
        "era Repair has no initial healing"
    );
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(puppetmaster::Ability::FireManeuver)
    ));
    step(&mut host, 77);
    let paid = capture(&host, injured.clone());
    assert!(paid.puppetmaster.player.repair.remaining > 0);
    assert!(paid.puppetmaster.player.repair.phase > 0);
    assert_eq!(paid.pets.player().hp(), hp);
    assert_eq!(paid.inventory.count(oil), 1);
    paid.validate().unwrap();
    (old.clone(), paid.clone())
}

fn paid_autonomous_cure() -> Snapshot {
    let (_, mut saved) = paid_repair();
    saved.pets.arrive();
    saved.puppetmaster.arrive();
    saved.zone = 42;
    let mut host = crate::beastmaster_record_tests::source_authority(saved.clone(), true);
    let mut cp = host.checkpoint();
    cp.health.hp = 1;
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
    host.restore(cp.clone()).unwrap();
    assert!(send(&mut host, Command::SelectTarget(Some(enemy))));
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(puppetmaster::Ability::Deploy)
    ));
    let mp = host.state().pets.player().mp();
    let master_mp = host.state().magic.mana;
    for _ in 0..8 {
        step(&mut host, 1);
        if host.state().puppetmaster.player.pending.is_some() {
            break;
        }
    }
    let paid = crate::snapshot_checkpoint(&(host.checkpoint()), 42, crate::saved_camera(&(saved)));
    let receipt = paid
        .puppetmaster
        .player
        .pending
        .expect("autonomous healing decision");
    assert_eq!(receipt.action, puppetmaster::Action::Cure);
    assert_eq!(
        receipt.target,
        world_core::pets::Target::Friendly(world_core::pets::Recipient::Player)
    );
    assert_eq!(receipt.mp, 8);
    assert_eq!(paid.pets.player().mp(), mp - receipt.mp);
    assert_eq!(paid.magic.mana, master_mp);
    assert_eq!(paid.health.hp, 1);
    assert!(paid.pets.player().pending().unwrap().remaining > 0);
    paid.validate().unwrap();
    paid
}

#[test]
fn puppetmaster_autonomous_pending_pet_cast_survives_save_and_fresh_disk_continue_once() {
    let paid = paid_autonomous_cure();
    let root = temporary("pending-cure128");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    assert_eq!(store.read().unwrap(), paid.clone());
    let mut direct = crate::beastmaster_record_tests::source_authority(paid.clone(), true);
    let mut continued =
        crate::beastmaster_record_tests::source_authority(store.read().unwrap(), true);
    assert_eq!(
        continued.state().puppetmaster.player.pending,
        paid.puppetmaster.player.pending
    );
    assert_eq!(
        continued.state().pets.player().mp(),
        paid.pets.player().mp()
    );
    let frames = usize::from(paid.pets.player().pending().unwrap().remaining);
    step(&mut direct, frames);
    step(&mut continued, frames);
    let completed = crate::snapshot_checkpoint(
        &(continued.checkpoint()),
        42,
        crate::saved_camera(&(paid.clone())),
    );
    let uninterrupted = crate::snapshot_checkpoint(
        &(direct.checkpoint()),
        42,
        crate::saved_camera(&(paid.clone())),
    );
    assert_eq!(completed.clone(), uninterrupted.clone());
    assert!(completed.health.hp > paid.health.hp);
    assert!(completed.puppetmaster.player.pending.is_none());
    assert!(completed.pets.player().pending().is_none());
    assert_eq!(completed.pets.player().mp(), paid.pets.player().mp());
    assert_eq!(completed.magic.mana, paid.magic.mana);
    let count = continued.state().battle.entries().iter().filter(|event| matches!(
        event.kind, world_core::battle::Kind::PetHit { target: world_core::pets::Target::Friendly(world_core::pets::Recipient::Player), amount, outgoing:true, .. } if amount>0
    )).count();
    assert_eq!(count, 1);
    store.write(completed.clone()).unwrap();
    let mut second = crate::beastmaster_record_tests::source_authority(store.read().unwrap(), true);
    step(&mut second, 3);
    assert!(second.state().puppetmaster.player.pending.is_none());
    assert_eq!(
        second.state().pets.player().mp(),
        completed.pets.player().mp()
    );
    assert!(second.state().battle.entries().iter().all(|event| !matches!(
        event.kind, world_core::battle::Kind::PetHit { target:world_core::pets::Target::Friendly(world_core::pets::Recipient::Player), amount, outgoing:true, .. } if amount>0
    )));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_aligned_pet_and_job_receipts_cannot_forge_free_or_unearned_spell_casts() {
    let paid = paid_autonomous_cure();
    let original = paid.encode();
    let root = temporary("forged-paid-cure128");
    fs::create_dir_all(&root).unwrap();
    let store = SaveStore::new(&root, paid.zone);
    for (action, mp) in [
        (puppetmaster::Action::Cure, 0u16),
        (puppetmaster::Action::CureV, 135u16),
    ] {
        let mut forged = paid.clone();
        let receipt = forged.puppetmaster.player.pending.as_mut().unwrap();
        receipt.action = action;
        receipt.mp = mp;
        let mut pet_bytes = forged.pets.player().encode();
        // Frozen PET actor offsets: action160, paidMP166. Both independent
        // records agree, so rejection must inspect eligibility and real cost.
        pet_bytes[160..162].copy_from_slice(&(action as u16).to_le_bytes());
        pet_bytes[166..168].copy_from_slice(&mp.to_le_bytes());
        *forged.pets.player_mut() = world_core::pets::State::decode(&pet_bytes).unwrap();
        forged.puppetmaster.validate().unwrap();
        let mut bytes = original.clone();
        bytes[WAVE_D_SAM_SIZE - 8..PET_SIZE - 8].copy_from_slice(&forged.pets.encode());
        bytes[SUMMONER_SIZE - 8..SUMMONER_SIZE - 8 + 1024]
            .copy_from_slice(&forged.puppetmaster.encode());
        rehash(&mut bytes);
        fs::write(&store.path, &bytes).unwrap();
        assert!(store.read().is_err(), "forged {action:?} with MP cost {mp}");
        assert_eq!(fs::read(&store.path).unwrap(), bytes);
    }
    fs::remove_dir_all(root).unwrap();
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
            name: "PUP destination fixture".into(),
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
    saved.pets = Default::default();
    saved.party_battle.arrive();
    saved.field_magic.arrive();
    saved.validate().unwrap();
    saved
}

#[test]
fn puppetmaster_journal112_migration_backup_failed_destination_and_stale_travel_are_atomic() {
    let (old, earned) = paid_repair();
    let profile = Profile::new("PupJournal".into()).unwrap();
    let root = temporary("travel112");
    let store = Store::new(&root, &profile).unwrap();
    let first = Journal::new(&profile, old.clone()).unwrap();
    store.commit(None, &first).unwrap();
    let original = fs::read(store.path()).unwrap();
    assert_eq!(&original[8..12], &111u32.to_le_bytes());
    let upgraded = first.checkpoint(earned.clone()).unwrap();
    store.commit(Some(first.revision()), &upgraded).unwrap();
    let upgraded_bytes = fs::read(store.path()).unwrap();
    assert_eq!(&upgraded_bytes[8..12], &112u32.to_le_bytes());
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        save::fingerprint(&original)
    ));
    assert_eq!(fs::read(&backup).unwrap(), original);
    let loaded = store.load().unwrap().unwrap();
    assert_eq!(loaded.active(), earned);
    let target = destination(old);
    let mut invalid = target.clone();
    invalid.position[0] = f32::NAN;
    assert!(loaded.arrive(earned.clone(), invalid.clone()).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), upgraded_bytes);
    let arrived = loaded.arrive(earned.clone(), target.clone()).unwrap();
    assert_eq!(arrived.puppetmaster, earned.puppetmaster);
    assert_eq!(arrived.puppetmaster_rewards, earned.puppetmaster_rewards);
    assert_eq!(arrived.wallet, earned.wallet);
    assert_eq!(arrived.inventory, earned.inventory);
    assert_eq!(arrived.health, earned.health);
    assert_eq!(arrived.magic, earned.magic);
    let transaction = loaded.travel(earned.clone(), arrived).unwrap();
    let competing = loaded.checkpoint(earned.clone()).unwrap();
    store.commit(Some(loaded.revision()), &competing).unwrap();
    let competing_bytes = fs::read(store.path()).unwrap();
    assert!(store.commit(Some(loaded.revision()), &transaction).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), competing_bytes);
    let current = store.load().unwrap().unwrap();
    let arrived = current.arrive(earned.clone(), target.clone()).unwrap();
    let transaction = current.travel(earned.clone(), arrived).unwrap();
    store
        .commit(Some(current.revision()), &transaction)
        .unwrap();
    let continued = store.load().unwrap().unwrap();
    assert_eq!(continued.active().zone, target.zone);
    assert_eq!(
        continued.active().puppetmaster_rewards,
        earned.puppetmaster_rewards
    );
    assert_eq!(continued.active().wallet, earned.wallet);
    assert_eq!(continued.active().inventory, earned.inventory);
    assert_eq!(continued.active().health, earned.health);
    assert_eq!(continued.active().puppetmaster, earned.puppetmaster);
    assert_eq!(
        continued.active().pets.player().hp(),
        earned.pets.player().hp()
    );
    assert_eq!(
        continued.active().pets.player().mp(),
        earned.pets.player().mp()
    );
    assert_eq!(
        continued.active().pets.player().generation(),
        earned.pets.player().generation()
    );
    assert!(!continued.active().pets.player().placed());
    assert_eq!(fs::read(&backup).unwrap(), original);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_actual_paid_repair_and_maneuver_continue_exactly_without_a_second_oil_or_refill() {
    let (_, paid) = paid_repair();
    let root = temporary("paid-repair-continue128");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    let loaded = store.read().unwrap();
    assert_eq!(loaded, paid);
    let mut direct = crate::beastmaster_record_tests::source_authority(paid.clone(), false);
    let mut continued = crate::beastmaster_record_tests::source_authority(loaded, false);
    assert_eq!(
        continued.state().pets.player().hp(),
        paid.pets.player().hp()
    );
    assert_eq!(
        continued.state().puppetmaster.player,
        paid.puppetmaster.player
    );
    assert!(send(&mut continued, Command::TogglePause));
    let frozen = continued.checkpoint();
    step(&mut continued, 60);
    assert_eq!(continued.state().puppetmaster, frozen.puppetmaster);
    assert_eq!(continued.state().pets, frozen.pets);
    assert!(send(&mut continued, Command::TogglePause));
    let frames = usize::from(paid.puppetmaster.player.repair.phase);
    step(&mut direct, frames - 1);
    step(&mut continued, frames - 1);
    assert_eq!(
        continued.state().pets.player().hp(),
        paid.pets.player().hp()
    );
    step(&mut direct, 1);
    step(&mut continued, 1);
    let pulsed = capture(&continued, paid.clone());
    assert_eq!(pulsed.clone(), capture(&direct, paid.clone()));
    assert_eq!(pulsed.pets.player().hp(), paid.pets.player().hp() + 10);
    assert_eq!(pulsed.inventory.count(Item::decode(18731).unwrap()), 1);
    assert_eq!(pulsed.wallet, paid.wallet);
    assert!(pulsed.puppetmaster.recast(puppetmaster::Ability::Repair) > 0);
    let before = continued.checkpoint();
    assert!(!send(
        &mut continued,
        Command::UsePuppetmasterAbility(puppetmaster::Ability::Repair)
    ));
    assert_eq!(continued.checkpoint(), before.clone());
    store.write(pulsed.clone()).unwrap();
    let second = crate::beastmaster_record_tests::source_authority(store.read().unwrap(), false);
    assert_eq!(second.state().puppetmaster, pulsed.puppetmaster);
    assert_eq!(second.state().pets, pulsed.pets);
    assert_eq!(second.state().inventory, pulsed.inventory);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_generic_orders_cannot_bypass_retrieve_or_injured_deactivate_recovery() {
    let (_, paid) = paid_repair();
    let mut host = crate::beastmaster_record_tests::source_authority(paid, false);
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(puppetmaster::Ability::Retrieve)
    ));
    let before = host.checkpoint();
    assert!(!send(
        &mut host,
        Command::PetOrder(world_core::pets::Command::Follow)
    ));
    assert_eq!(host.checkpoint(), before.clone());
    assert!(!send(
        &mut host,
        Command::PetOrder(world_core::pets::Command::Stay)
    ));
    assert_eq!(host.checkpoint(), before.clone());
    assert!(send(
        &mut host,
        Command::PetOrder(world_core::pets::Command::Dismiss)
    ));
    assert!(!host.state().pets.player().present());
    assert!(
        host.state()
            .puppetmaster
            .recast(puppetmaster::Ability::Activate)
            > 0
    );
    assert!(
        host.state()
            .puppetmaster
            .recast(puppetmaster::Ability::Deactivate)
            > 0
    );
    assert_eq!(
        host.state().inventory.count(Item::decode(18731).unwrap()),
        1
    );
    let before = host.checkpoint();
    assert!(!send(
        &mut host,
        Command::UsePuppetmasterAbility(puppetmaster::Ability::Activate)
    ));
    assert!(!send(
        &mut host,
        Command::PetOrder(world_core::pets::Command::Dismiss)
    ));
    assert_eq!(host.checkpoint(), before.clone());
}

#[test]
fn puppetmaster_old127_and_explicit_empty128_decode_without_grants_or_resource_changes() {
    let old = old127();
    let previous = old.encode();
    let restored = Snapshot::decode(&previous).unwrap();
    assert_eq!(restored.clone(), old.clone());
    assert_eq!(restored.encode(), previous);
    assert_no_pup_grants(restored.clone());
    let bytes = empty128(old.clone());
    assert_eq!(bytes.len() - previous.len(), 1152);
    assert_eq!(&bytes[..8], &previous[..8]);
    assert_eq!(
        &bytes[12..SUMMONER_SIZE - 8],
        &previous[12..SUMMONER_SIZE - 8]
    );
    let restored = Snapshot::decode(&bytes).unwrap();
    assert_eq!(restored.clone(), old.clone());
    assert_no_pup_grants(restored.clone());
    assert_eq!(restored.career, old.career);
    assert_eq!(restored.inventory, old.inventory);
    assert_eq!(restored.storage, old.storage);
    assert_eq!(restored.wallet, old.wallet);
    assert_eq!(restored.health, old.health);
    assert_eq!(restored.magic, old.magic);
    assert_eq!(restored.pets, old.pets);
}

#[test]
fn puppetmaster_nonempty128_preserves_complete127_prefix_and_refuses_lossy_downgrade() {
    let old = old127();
    let previous = old.encode();
    let current = owned128();
    let bytes = current.encode();
    assert_eq!(&bytes[8..12], &128u32.to_le_bytes());
    assert_eq!(bytes.len(), SUMMONER_SIZE + 1152);
    assert_eq!(&bytes[..8], &previous[..8]);
    assert_eq!(
        &bytes[12..SUMMONER_SIZE - 8],
        &previous[12..SUMMONER_SIZE - 8]
    );
    assert_eq!(Snapshot::decode(&bytes).unwrap(), current.clone());
    assert_eq!(current.career, old.career);
    assert_eq!(current.inventory, old.inventory);
    assert_eq!(current.wallet, old.wallet);
    assert_eq!(current.health, old.health);
    assert_eq!(current.magic, old.magic);
    assert_eq!(current.pets, old.pets);
    assert_eq!(current.summoner_rewards, old.summoner_rewards);
    assert!(std::panic::catch_unwind(|| current.encode_extended(127)).is_err());
}

#[test]
fn puppetmaster_valid_inner_records_cannot_forge_unowned_configuration_in_an_outer_save() {
    let saved = owned128();
    let original = saved.encode();
    let mut unowned_frame = saved.puppetmaster;
    assert!(unowned_frame
        .configure(
            puppetmaster::Head::Valoredge,
            puppetmaster::Frame::Valoredge,
            63,
            15,
            false,
        )
        .unwrap());
    let mut unowned_attachment = saved.puppetmaster;
    assert!(unowned_attachment
        .equip_attachment(0, 2238, u64::MAX, false)
        .unwrap());
    let root = temporary("cross-record-forgery128");
    fs::create_dir_all(&root).unwrap();
    let store = SaveStore::new(&root, saved.zone);
    for configuration in [unowned_frame, unowned_attachment] {
        configuration.validate().unwrap();
        assert_eq!(
            puppetmaster::State::decode(&configuration.encode()).unwrap(),
            configuration
        );
        let mut forged = original.clone();
        forged[SUMMONER_SIZE - 8..SUMMONER_SIZE - 8 + 1024]
            .copy_from_slice(&configuration.encode());
        rehash(&mut forged);
        fs::write(&store.path, &forged).unwrap();
        assert!(
            store.read().is_err(),
            "configuration must match earned ownership"
        );
        assert_eq!(fs::read(&store.path).unwrap(), forged);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_rechecks_new_tail_structure_even_with_a_recomputed_outer_checksum() {
    let old = old127();
    let bytes = empty128(old.clone());
    let state = SUMMONER_SIZE - 8;
    let rewards = state + 1024;
    let root = temporary("forged128");
    fs::create_dir_all(&root).unwrap();
    let store = SaveStore::new(&root, old.zone);
    // Header identities, record revisions and terminal reserved bytes belong to
    // the inner codecs; the ordinary outer checksum cannot authorize them.
    for at in [
        state,
        state + 4,
        state + 8,
        rewards,
        rewards + 4,
        rewards + 8,
        bytes.len() - 9,
    ] {
        let mut forged = bytes.clone();
        forged[at] ^= 0x80;
        rehash(&mut forged);
        fs::write(&store.path, &forged).unwrap();
        assert!(store.read().is_err(), "forged PUP append byte {at}");
        assert_eq!(fs::read(&store.path).unwrap(), forged);
    }
    let mut downgraded = bytes.clone();
    downgraded[8..12].copy_from_slice(&127u32.to_le_bytes());
    rehash(&mut downgraded);
    assert!(Snapshot::decode(&downgraded).is_err());
    assert!(Snapshot::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes;
    extra.push(0);
    assert!(Snapshot::decode(&extra).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_empty_tail_disk_continue_and_journal_roundtrip_never_enable_or_grant() {
    let old = old127();
    let root = temporary("empty-continue128");
    fs::create_dir_all(&root).unwrap();
    let save = SaveStore::new(&root, old.zone);
    fs::write(&save.path, empty128(old.clone())).unwrap();
    let first = save.read().unwrap();
    assert_eq!(first, old.clone());
    assert_no_pup_grants(first.clone());
    save.write(first.clone()).unwrap();
    let second = save.read().unwrap();
    assert_eq!(second, first);
    assert_no_pup_grants(second.clone());
    assert_eq!(fs::read(&save.path).unwrap(), old.encode());
    let profile = Profile::new("PupCompatibility".into()).unwrap();
    let journal = Journal::new(&profile, second).unwrap();
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let loaded = store.load().unwrap().unwrap();
    assert_eq!(loaded.active(), old.clone());
    assert_no_pup_grants(loaded.active());
    assert!(world_core::job_access::capabilities(world_core::jobs::Job::Puppetmaster).complete());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_legacy_profile5_keeps_its_exact_identity_and_injured_resources_without_assembly_grants(
) {
    let saved = legacy_profile_five();
    let expected = world_core::pets::profile(5).unwrap().reference;
    assert_eq!(expected.revision, 1);
    assert_eq!(
        expected.fingerprint,
        world_core::area::fingerprint(b"profile 5 1 Harlequin automaton 100 8 50 3 6 240")
    );
    let bytes = saved.encode();
    assert_eq!(bytes.len(), SUMMONER_SIZE);
    assert_eq!(&bytes[8..12], &127u32.to_le_bytes());
    let restored = Snapshot::decode(&bytes).unwrap();
    assert_eq!(restored.clone(), saved.clone());
    assert_eq!(restored.encode(), bytes);
    assert_eq!(restored.pets.player().profile_reference(), Some(expected));
    assert_no_pup_grants(restored.clone());
    let root = temporary("legacy-profile5");
    let store = SaveStore::new(&root, saved.zone);
    store.write(restored.clone()).unwrap();
    let continued = store.read().unwrap();
    assert_eq!(continued.pets, saved.pets);
    assert_eq!(continued.pets.player().hp(), saved.pets.player().hp());
    assert_eq!(continued.pets.player().mp(), saved.pets.player().mp());
    assert_eq!(continued.pets.player().recast(0), 431);
    assert_no_pup_grants(continued.clone());
    let restored_host = crate::beastmaster_record_tests::source_authority(continued, false);
    assert_eq!(restored_host.state().pets, saved.pets);
    assert_eq!(restored_host.state().puppetmaster, Default::default());
    assert_eq!(
        restored_host.state().puppetmaster_rewards,
        Default::default()
    );
    assert!(world_core::job_access::capabilities(Job::Puppetmaster).complete());
    fs::remove_dir_all(root).unwrap();
}
