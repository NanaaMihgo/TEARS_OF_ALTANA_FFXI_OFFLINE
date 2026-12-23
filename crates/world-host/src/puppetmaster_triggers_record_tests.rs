//! Independent PAX130/114 compatibility, paid-trigger and Continue evidence.
//! Private fixtures keep PUP gated and do not establish earned acceptance.
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, PUPPETMASTER_EFFECTS_SIZE, PUPPETMASTER_TRIGGERS_SIZE},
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
    puppetmaster::Ability,
    puppetmaster_rewards::Component,
    puppetmaster_triggers as triggers,
};

static NEXT: AtomicU64 = AtomicU64::new(0);
fn temporary(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "ffxi-pax-{label}-{}-{}",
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
fn old129() -> Snapshot {
    let mut saved = old128();
    assert!(saved.puppetmaster_effects.adopt());
    saved.validate().unwrap();
    assert_eq!(&saved.encode()[8..12], &129u32.to_le_bytes());
    saved
}
fn explicit130(saved: Snapshot) -> Vec<u8> {
    let mut bytes = saved.encode();
    assert_eq!(bytes.len(), PUPPETMASTER_EFFECTS_SIZE);
    bytes.truncate(bytes.len() - 8);
    bytes.extend(triggers::Field::default().encode());
    bytes.extend([0; 8]);
    bytes[8..12].copy_from_slice(&130u32.to_le_bytes());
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
fn puppetmaster_triggers_old129_and_explicit_empty130_roundtrip_without_adoption_or_grants() {
    let old = old129();
    let original = old.encode();
    assert_eq!(Snapshot::decode(&original).unwrap(), old.clone());
    assert_eq!(Snapshot::decode(&original).unwrap().encode(), original);
    assert_eq!(triggers::RECORD_SIZE, 512);
    let bytes = explicit130(old.clone());
    assert_eq!(bytes.len(), PUPPETMASTER_TRIGGERS_SIZE);
    assert_eq!(bytes.len() - original.len(), 512);
    assert_eq!(&bytes[..8], &original[..8]);
    assert_eq!(
        &bytes[12..PUPPETMASTER_EFFECTS_SIZE - 8],
        &original[12..PUPPETMASTER_EFFECTS_SIZE - 8]
    );
    let decoded = Snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded.clone(), old.clone());
    assert!(!decoded.puppetmaster_triggers.used());
    assert!(!decoded.puppetmaster_triggers.adopted());
    assert_eq!(decoded.puppetmaster.encode(), old.puppetmaster.encode());
    assert_eq!(
        decoded.puppetmaster_rewards.encode(),
        old.puppetmaster_rewards.encode()
    );
    assert_eq!(
        decoded.puppetmaster_effects.encode(),
        old.puppetmaster_effects.encode()
    );
    let root = temporary("empty130");
    fs::create_dir_all(&root).unwrap();
    let store = SaveStore::new(&root, old.zone);
    fs::write(&store.path, bytes).unwrap();
    let first = store.read().unwrap();
    assert_eq!(first, old.clone());
    store.write(first).unwrap();
    let second = store.read().unwrap();
    assert_eq!(second, old.clone());
    assert_eq!(fs::read(&store.path).unwrap(), original);
    let profile = Profile::new("PaxOld".into()).unwrap();
    let journal = Journal::new(&profile, old.clone()).unwrap();
    let journal_store = Store::new(&root, &profile).unwrap();
    journal_store.commit(None, &journal).unwrap();
    let journal_bytes = fs::read(journal_store.path()).unwrap();
    assert_eq!(&journal_bytes[8..12], &113u32.to_le_bytes());
    let continued = journal_store.load().unwrap().unwrap();
    assert_eq!(continued.active(), old.clone());
    journal_store
        .commit(
            Some(continued.revision()),
            &continued.checkpoint(old.clone()).unwrap(),
        )
        .unwrap();
    assert_eq!(journal_store.load().unwrap().unwrap().active(), old.clone());
    assert!(world_core::job_access::capabilities(Job::Puppetmaster).complete());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_triggers_quiet_explicit_adoption_requires_pae_and_changes_only_pax_policy() {
    let mut host = station(old128());
    let before = host.checkpoint();
    assert!(host.state().puppetmaster_triggers_blocker().is_some());
    assert!(!send(&mut host, Command::AdoptPuppetmasterTriggers));
    assert_eq!(host.checkpoint(), before.clone());
    assert!(send(&mut host, Command::AdoptPuppetmasterMechanics));
    assert!(!host.state().puppetmaster_triggers.adopted());
    let mut old = capture(&host, old129());
    old.health.hp -= 1;
    if old.magic.mana > 0 {
        old.magic.mana -= 1;
    }
    host = station(old.clone());
    let before = capture(&host, old.clone());
    assert_eq!(host.state().puppetmaster_triggers_blocker(), None);
    assert!(send(&mut host, Command::AdoptPuppetmasterTriggers));
    let adopted = capture(&host, before.clone());
    let mut expected = before.clone();
    assert!(expected.puppetmaster_triggers.adopt());
    assert_eq!(
        adopted.clone(),
        expected.clone(),
        "quiet policy adoption cannot pay, refill, advance or reseed"
    );
    let previous = before.encode();
    let bytes = adopted.encode();
    assert_eq!(&bytes[8..12], &130u32.to_le_bytes());
    assert_eq!(bytes.len(), PUPPETMASTER_TRIGGERS_SIZE);
    assert_eq!(
        &bytes[12..PUPPETMASTER_EFFECTS_SIZE - 8],
        &previous[12..PUPPETMASTER_EFFECTS_SIZE - 8]
    );
    assert!(std::panic::catch_unwind(|| adopted.encode_extended(129)).is_err());
    let before = host.checkpoint();
    assert!(!send(&mut host, Command::AdoptPuppetmasterTriggers));
    assert_eq!(host.checkpoint(), before.clone());
    let root = temporary("adoption130");
    let store = SaveStore::new(&root, adopted.zone);
    store.write(adopted.clone()).unwrap();
    assert_eq!(store.read().unwrap(), adopted.clone());
    store.write(store.read().unwrap()).unwrap();
    assert_eq!(store.read().unwrap(), adopted.clone());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_triggers_fresh_paid_starter_adopts_both_policies_only_after_actual_payment() {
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
    assert!(!host.state().puppetmaster_effects.adopted());
    assert!(!host.state().puppetmaster_triggers.adopted());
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
    assert!(paid.puppetmaster_triggers.adopted());
    assert!(paid.puppetmaster_rewards.starter_earned());
    assert_eq!(paid.wallet.gil(), 9000);
    assert_eq!(paid.inventory.count(Item::decode(17859).unwrap()), 1);
    assert_eq!(paid.health, funded.health);
    assert_eq!(paid.magic, funded.magic);
    assert_eq!(paid.career, funded.career);
    assert_eq!(paid.pets, funded.pets);
    assert_eq!(&paid.encode()[8..12], &134u32.to_le_bytes());
    assert!(paid.puppetmaster_toolkit.adopted());
    assert!(paid.puppetmaster_damage.adopted());
    assert!(paid.puppetmaster_circuits.adopted());
    assert!(paid.puppetmaster_feedback.adopted());
    let before = host.checkpoint();
    assert!(!send(
        &mut host,
        Command::AcquirePuppetmasterComponent(Component::Starter)
    ));
    assert_eq!(host.checkpoint(), before.clone());
}

#[test]
fn puppetmaster_triggers_canonical_header_reserved_tail_and_forged_version_are_rechecked() {
    let mut adopted = old129();
    assert!(adopted.puppetmaster_triggers.adopt());
    let bytes = adopted.encode();
    let offset = PUPPETMASTER_EFFECTS_SIZE - 8;
    for at in [offset, offset + 4, offset + 8, offset + 63, offset + 511] {
        let mut forged = bytes.clone();
        forged[at] ^= 0x80;
        rehash(&mut forged);
        assert!(Snapshot::decode(&forged).is_err(), "forged PAX byte {at}");
    }
    let mut downgraded = bytes.clone();
    downgraded[8..12].copy_from_slice(&129u32.to_le_bytes());
    rehash(&mut downgraded);
    assert!(Snapshot::decode(&downgraded).is_err());
    assert!(Snapshot::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes;
    extra.push(0);
    assert!(Snapshot::decode(&extra).is_err());
}

fn deployed(attachments: &[u16], maneuver: Ability, low_hp: bool) -> Authority {
    deployed_at_level(attachments, maneuver, low_hp, 15)
}
fn deployed_at_level(attachments: &[u16], maneuver: Ability, low_hp: bool, level: u8) -> Authority {
    let mut saved = at_level(old129(), level, true);
    assert!(saved.puppetmaster_triggers.adopt());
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
    saved.puppetmaster_triggers.arrive();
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
    {
        let portable_data = cp.data_mut();
        portable_data.puppetmaster_effects.player.bind(
            portable_data.pets.player(),
            portable_data.puppetmaster.assembly(),
        )
    };
    {
        let portable_data = cp.data_mut();
        portable_data.puppetmaster_triggers.player.bind(
            portable_data.pets.player(),
            portable_data.puppetmaster.assembly(),
        )
    };
    if low_hp {
        let amount = cp.pets.player().hp() * 2 / 3;
        assert_eq!(cp.pets.player_mut().receive_damage(amount), amount);
    }
    host.restore(cp.clone()).unwrap();
    assert!(send(&mut host, Command::SelectTarget(Some(enemy))));
    assert!(send(&mut host, Command::UsePuppetmasterAbility(maneuver)));
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Deploy)
    ));
    host
}
fn wait_pending(host: &mut Authority, action: u16) -> Snapshot {
    for _ in 0..8 {
        step(host, 1);
        if host
            .state()
            .pets
            .player()
            .pending()
            .is_some_and(|q| q.action == action)
        {
            break;
        }
    }
    let saved =
        crate::snapshot_checkpoint(&(host.checkpoint()), 42, crate::saved_camera(&(old129())));
    assert_eq!(
        saved
            .pets
            .player()
            .pending()
            .expect("actual triggered action admission")
            .action,
        action
    );
    saved
}

#[test]
fn puppetmaster_triggers_actual_low_hp_replicator_spends_wind_once_before_pending_continue() {
    let mut host = deployed(&[2411, 2353], Ability::WindManeuver, true);
    let hp = host.state().pets.player().hp();
    let mp = host.state().pets.player().mp();
    let paid = wait_pending(&mut host, 466);
    assert_eq!(paid.puppetmaster_triggers.player.wind.unwrap().stacks, 1);
    assert_eq!(paid.puppetmaster.player.stacks(2), 0);
    assert_eq!(paid.puppetmaster_effects.player.pending.unwrap().shadows, 2);
    assert_eq!(paid.puppetmaster_effects.player.shadows, 0);
    assert!(
        paid.puppetmaster_triggers.player.replicator_recast
            > paid.puppetmaster_effects.player.replicator_clock
    );
    assert!(paid.puppetmaster_triggers.player.blink_rng > 0);
    assert_eq!(paid.pets.player().hp(), hp);
    assert_eq!(paid.pets.player().mp(), mp);
    assert_eq!(paid.pets.player().pending().unwrap().paid_mp, 0);
    assert_eq!(paid.pets.player().pending().unwrap().paid_tp, 0);
    let root = temporary("wind-payment");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    assert_eq!(store.read().unwrap(), paid.clone());
    let mut direct = crate::beastmaster_record_tests::source_authority(paid.clone(), true);
    let mut continued =
        crate::beastmaster_record_tests::source_authority(store.read().unwrap(), true);
    assert!(send(&mut continued, Command::TogglePause));
    let paused = continued.checkpoint();
    step(&mut continued, 30);
    assert_eq!(continued.checkpoint(), paused.clone());
    assert!(send(&mut continued, Command::TogglePause));
    let frames = usize::from(paid.pets.player().pending().unwrap().remaining);
    step(&mut direct, frames - 1);
    step(&mut continued, frames - 1);
    assert_eq!(continued.state().puppetmaster_effects.player.shadows, 0);
    assert!(continued
        .state()
        .puppetmaster_triggers
        .player
        .wind
        .is_some());
    step(&mut direct, 1);
    step(&mut continued, 1);
    let completed = capture(&continued, paid.clone());
    assert_eq!(completed.clone(), capture(&direct, paid.clone()));
    assert_eq!(completed.puppetmaster_effects.player.shadows, 2);
    assert_eq!(completed.puppetmaster_effects.player.shadow_duration, 3600);
    assert_eq!(
        completed.puppetmaster_triggers.player.blink_rng,
        paid.puppetmaster_triggers.player.blink_rng,
        "unattacked Continue may not draw or reseed Blink RNG"
    );
    assert!(completed.puppetmaster_triggers.player.wind.is_none());
    assert!(completed.puppetmaster_effects.player.pending.is_none());
    assert_eq!(completed.puppetmaster.player.stacks(2), 0);
    assert_eq!(completed.pets.player().mp(), mp);
    store.write(completed.clone()).unwrap();
    let mut second = crate::beastmaster_record_tests::source_authority(store.read().unwrap(), true);
    step(&mut second, 3);
    assert_eq!(second.state().puppetmaster_effects.player.shadows, 2);
    assert_eq!(
        second.state().puppetmaster_triggers.player.blink_rng,
        completed.puppetmaster_triggers.player.blink_rng
    );
    assert!(second.state().puppetmaster_triggers.player.wind.is_none());
    assert!(second.state().pets.player().pending().is_none());
    assert_eq!(second.state().puppetmaster.player.stacks(2), 0);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_triggers_actual_fire_spikes_activate_at_impact_continue_once_and_keep_fire() {
    let mut host = deployed(&[2347, 2353], Ability::FireManeuver, false);
    let paid = wait_pending(&mut host, 467);
    let receipt = paid.puppetmaster_triggers.player.spikes.unwrap();
    assert_eq!(receipt.fire, 1);
    assert_eq!(receipt.optic, 2);
    assert_eq!(receipt.power, 20);
    assert_eq!(paid.puppetmaster_triggers.player.spikes_duration, 0);
    assert_eq!(paid.puppetmaster_triggers.player.spikes_power, 0);
    assert!(paid.puppetmaster_triggers.player.spikes_recast > 0);
    assert_eq!(paid.puppetmaster.player.stacks(0), 1);
    assert!(paid.puppetmaster.player.pending.is_none());
    assert!(paid.puppetmaster_effects.player.pending.is_none());
    assert_eq!(paid.pets.player().pending().unwrap().paid_mp, 0);
    assert_eq!(paid.pets.player().pending().unwrap().paid_tp, 0);
    let root = temporary("spikes-payment");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    let mut direct = crate::beastmaster_record_tests::source_authority(paid.clone(), true);
    let mut continued =
        crate::beastmaster_record_tests::source_authority(store.read().unwrap(), true);
    let frames = usize::from(paid.pets.player().pending().unwrap().remaining);
    step(&mut direct, frames - 1);
    step(&mut continued, frames - 1);
    assert_eq!(
        continued
            .state()
            .puppetmaster_triggers
            .player
            .spikes_duration,
        0
    );
    step(&mut direct, 1);
    step(&mut continued, 1);
    let completed = capture(&continued, paid.clone());
    assert_eq!(completed.clone(), capture(&direct, paid.clone()));
    assert_eq!(completed.puppetmaster_triggers.player.spikes_duration, 3600);
    assert_eq!(
        completed.puppetmaster_triggers.player.spikes_power,
        receipt.power
    );
    assert!(completed.puppetmaster_triggers.player.spikes.is_none());
    assert_eq!(completed.puppetmaster.player.stacks(0), 1);
    assert_eq!(completed.pets.player().mp(), paid.pets.player().mp());
    store.write(completed.clone()).unwrap();
    let mut second = crate::beastmaster_record_tests::source_authority(store.read().unwrap(), true);
    step(&mut second, 3);
    assert_eq!(
        second.state().puppetmaster_triggers.player.spikes_duration,
        3597
    );
    assert_eq!(
        second.state().puppetmaster_triggers.player.spikes_power,
        receipt.power
    );
    assert!(second.state().puppetmaster_triggers.player.spikes.is_none());
    assert!(second.state().pets.player().pending().is_none());
    assert_eq!(second.state().puppetmaster.player.stacks(0), 1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_triggers_aligned_pet_spikes_target_and_old_wind_quantity_forgery_are_rejected() {
    use world_core::pets::{Recipient, Target};
    let mut spikes_host = deployed(&[2347, 2353], Ability::FireManeuver, false);
    let spikes = wait_pending(&mut spikes_host, 467);
    let mut forged = spikes.clone();
    forged
        .puppetmaster_triggers
        .player
        .spikes
        .as_mut()
        .unwrap()
        .target = Target::Friendly(Recipient::Player);
    let mut pet = forged.pets.player().encode();
    // Frozen PET pending target occupies184..200: target tag2, friendly
    // recipient tag1 means Player. Preserve clocks, costs and windup exactly.
    pet[184..200].fill(0);
    pet[184] = 2;
    pet[185] = 1;
    *forged.pets.player_mut() = world_core::pets::State::decode(&pet).unwrap();
    let mut bytes = spikes.encode();
    bytes[crate::save::WAVE_D_SAM_SIZE - 8..crate::save::PET_SIZE - 8]
        .copy_from_slice(&forged.pets.encode());
    bytes[PUPPETMASTER_EFFECTS_SIZE - 8..PUPPETMASTER_TRIGGERS_SIZE - 8]
        .copy_from_slice(&forged.puppetmaster_triggers.encode());
    rehash(&mut bytes);
    let root = temporary("forged-triggers");
    fs::create_dir_all(&root).unwrap();
    let store = SaveStore::new(&root, spikes.zone);
    fs::write(&store.path, &bytes).unwrap();
    assert!(
        store.read().is_err(),
        "both records agree on a target that is not the paid self recipient"
    );
    assert_eq!(fs::read(&store.path).unwrap(), bytes);
    let mut wind_host = deployed(&[2411, 2353], Ability::WindManeuver, true);
    let wind = wait_pending(&mut wind_host, 466);
    let mut forged = wind.clone();
    forged
        .puppetmaster_effects
        .player
        .pending
        .as_mut()
        .unwrap()
        .shadows = 6;
    forged.puppetmaster_effects.validate().unwrap();
    let mut bytes = wind.encode();
    bytes[crate::save::PUPPETMASTER_SIZE - 8..PUPPETMASTER_EFFECTS_SIZE - 8]
        .copy_from_slice(&forged.puppetmaster_effects.encode());
    rehash(&mut bytes);
    assert!(
        Snapshot::decode(&bytes).is_err(),
        "old PAE quantity scaling cannot forge new two-image admission"
    );
    forged = wind.clone();
    forged.puppetmaster_triggers.player.wind = None;
    let mut bytes = wind.encode();
    bytes[PUPPETMASTER_EFFECTS_SIZE - 8..PUPPETMASTER_TRIGGERS_SIZE - 8]
        .copy_from_slice(&forged.puppetmaster_triggers.encode());
    rehash(&mut bytes);
    assert!(
        Snapshot::decode(&bytes).is_err(),
        "PAX admission needs its consumed Wind receipt"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_triggers_all_visited_journal114_adoption_backup_cas_retry_and_second_continue_are_atomic(
) {
    let host = station(old129());
    let home = capture(&host, old129());
    let home_area = host.state().area.as_ref().unwrap().as_ref().clone();
    let mut destination = home.clone();
    destination.zone = 42;
    let field_host = crate::beastmaster_record_tests::source_authority(destination.clone(), true);
    let field_area = field_host.state().area.as_ref().unwrap().as_ref().clone();
    let destination = capture(&field_host, destination.clone());
    let areas = [home_area.clone(), field_area];
    let profile = Profile::new("PaxVisits".into()).unwrap();
    let first = Journal::new(&profile, home.clone()).unwrap();
    let arrived = first.arrive(home.clone(), destination.clone()).unwrap();
    let away = first.travel(home.clone(), arrived.clone()).unwrap();
    let returned = away.arrive(arrived.clone(), home.clone()).unwrap();
    let journal = away
        .travel(arrived, returned.clone())
        .unwrap()
        .first_commit();
    assert_eq!(journal.world_count(), 2);
    let root = temporary("journal114");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let original = fs::read(store.path()).unwrap();
    assert_eq!(&original[8..12], &113u32.to_le_bytes());
    assert!(journal
        .adopt_puppetmaster_triggers_from(returned.clone(), std::slice::from_ref(&home_area))
        .is_err());
    assert!(journal
        .adopt_puppetmaster_triggers_from(returned.clone(), &[home_area.clone(), home_area])
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), original);
    let candidate = journal
        .adopt_puppetmaster_triggers_from(returned.clone(), &areas)
        .unwrap()
        .unwrap();
    let competing = journal.checkpoint(returned).unwrap();
    store.commit(Some(journal.revision()), &competing).unwrap();
    let latest_original = fs::read(store.path()).unwrap();
    assert!(store.commit(Some(journal.revision()), &candidate).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), latest_original);
    assert!(store
        .adopt_puppetmaster_triggers(journal.revision(), &areas)
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), latest_original);
    let current = store.load().unwrap().unwrap();
    assert!(store
        .adopt_puppetmaster_triggers(current.revision(), &areas)
        .unwrap());
    let upgraded_bytes = fs::read(store.path()).unwrap();
    assert_eq!(&upgraded_bytes[8..12], &114u32.to_le_bytes());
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
        assert!(expected.puppetmaster_triggers.adopt());
        assert_eq!(
            after, expected,
            "adoption may change only the explicit policy flag"
        );
    }
    assert!(!store
        .adopt_puppetmaster_triggers(upgraded.revision(), &areas)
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
    assert!(next_world.puppetmaster_triggers.adopted());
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
fn puppetmaster_triggers_interrupted_wind_and_fire_channels_keep_paid_clocks_without_effect_or_refund(
) {
    for (attachments, maneuver, low_hp, action) in [
        (&[2411, 2353][..], Ability::WindManeuver, true, 466),
        (&[2347, 2353][..], Ability::FireManeuver, false, 467),
    ] {
        let mut host = deployed(attachments, maneuver, low_hp);
        let paid = wait_pending(&mut host, action);
        assert!(send(
            &mut host,
            Command::UsePuppetmasterAbility(Ability::Retrieve)
        ));
        let cancelled = capture(&host, paid.clone());
        assert!(cancelled.pets.player().pending().is_none());
        assert!(cancelled.puppetmaster_triggers.player.wind.is_none());
        assert!(cancelled.puppetmaster_triggers.player.spikes.is_none());
        assert!(cancelled.puppetmaster_effects.player.pending.is_none());
        assert_eq!(cancelled.puppetmaster_effects.player.shadows, 0);
        assert_eq!(cancelled.puppetmaster_triggers.player.spikes_duration, 0);
        assert_eq!(cancelled.puppetmaster_triggers.player.spikes_power, 0);
        assert_eq!(
            cancelled.puppetmaster_triggers.player.replicator_recast,
            paid.puppetmaster_triggers.player.replicator_recast
        );
        assert_eq!(
            cancelled.puppetmaster_triggers.player.spikes_recast,
            paid.puppetmaster_triggers.player.spikes_recast
        );
        assert_eq!(
            cancelled.puppetmaster_triggers.player.blink_rng,
            paid.puppetmaster_triggers.player.blink_rng
        );
        assert_eq!(cancelled.pets.player().hp(), paid.pets.player().hp());
        assert_eq!(cancelled.pets.player().mp(), paid.pets.player().mp());
        assert_eq!(cancelled.puppetmaster.player.stacks(2), 0);
        assert_eq!(
            cancelled.puppetmaster.player.stacks(0),
            u16::from(action == 467)
        );
        let root = temporary("interrupted");
        let store = SaveStore::new(&root, cancelled.zone);
        store.write(cancelled.clone()).unwrap();
        let mut continued =
            crate::beastmaster_record_tests::source_authority(store.read().unwrap(), true);
        step(&mut continued, 70);
        assert_eq!(continued.state().puppetmaster_effects.player.shadows, 0);
        assert_eq!(
            continued
                .state()
                .puppetmaster_triggers
                .player
                .spikes_duration,
            0
        );
        assert!(continued.state().pets.player().pending().is_none());
        assert_eq!(continued.state().puppetmaster.player.stacks(2), 0);
        assert_eq!(
            continued.state().puppetmaster_triggers.player.blink_rng,
            paid.puppetmaster_triggers.player.blink_rng
        );
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn puppetmaster_triggers_replicator_has_real_hp_gate_and_damage_gauge_changes_that_gate() {
    let mut healthy = deployed(&[2411], Ability::WindManeuver, false);
    let seed = healthy.state().puppetmaster_triggers.player.blink_rng;
    step(&mut healthy, 8);
    assert!(healthy
        .state()
        .pets
        .player()
        .pending()
        .is_none_or(|p| p.action != 466));
    assert_eq!(healthy.state().puppetmaster.player.stacks(2), 1);
    assert_eq!(
        healthy
            .state()
            .puppetmaster_triggers
            .player
            .replicator_recast,
        0
    );
    assert_eq!(healthy.state().puppetmaster_triggers.player.blink_rng, seed);
    let mut gauged = deployed(&[2411, 2264], Ability::WindManeuver, false);
    let mut cp = gauged.checkpoint();
    let damage = cp.pets.player().hp() * 35 / 100;
    assert_eq!(cp.pets.player_mut().receive_damage(damage), damage);
    let hp = cp.pets.player().hp();
    gauged.restore(cp.clone()).unwrap();
    let paid = wait_pending(&mut gauged, 466);
    assert_eq!(paid.pets.player().hp(), hp);
    assert_eq!(paid.puppetmaster.player.stacks(2), 0);
    assert_eq!(paid.puppetmaster_triggers.player.wind.unwrap().stacks, 1);
}

#[test]
fn puppetmaster_triggers_actual_live_departure_travel_and_second_continue_retain_rng_finite_effects_and_clocks(
) {
    for (attachments, maneuver, low_hp, action) in [
        (&[2411, 2353][..], Ability::WindManeuver, true, 466),
        (&[2347, 2353][..], Ability::FireManeuver, false, 467),
    ] {
        let mut host = deployed(attachments, maneuver, low_hp);
        // The fight ends at the home range, which this small floor holds.
        host.set_chase_range(0.);
        let paid = wait_pending(&mut host, action);
        step(
            &mut host,
            usize::from(paid.pets.player().pending().unwrap().remaining),
        );
        assert!(send(
            &mut host,
            Command::UsePuppetmasterAbility(Ability::Retrieve)
        ));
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
        let before = host.checkpoint();
        assert!(before.puppetmaster_triggers.player.blink_rng > 0);
        assert!(before.puppetmaster_triggers.player.wind.is_none());
        assert!(before.puppetmaster_triggers.player.spikes.is_none());
        if action == 466 {
            assert_eq!(before.puppetmaster_effects.player.shadows, 2);
            assert!(before.puppetmaster_triggers.player.replicator_recast > 0);
        } else {
            assert_eq!(before.puppetmaster_triggers.player.spikes_power, 20);
            assert!(before.puppetmaster_triggers.player.spikes_duration > 0);
            assert!(before.puppetmaster_triggers.player.spikes_recast > 0);
        }
        let departure = host.pet_departure_checkpoint().unwrap();
        assert_eq!(host.checkpoint(), before.clone());
        assert_eq!(
            departure.puppetmaster_triggers,
            before.puppetmaster_triggers
        );
        assert!(departure.pets.player().placed());
        host.preflight_restore(departure.clone()).unwrap();
        assert_eq!(host.checkpoint(), before.clone());
        let outgoing =
            crate::snapshot_checkpoint(&(departure), 42, crate::saved_camera(&(old129())));
        outgoing.validate().unwrap();
        let restored = crate::beastmaster_record_tests::source_authority(outgoing.clone(), true);
        assert_eq!(
            restored.state().puppetmaster_triggers,
            outgoing.puppetmaster_triggers
        );
        let mut destination = outgoing.clone();
        destination.zone = world_core::campaign::SOUTHERN_SAN_DORIA;
        destination.pets.arrive();
        destination.puppetmaster.arrive();
        destination.puppetmaster_effects.arrive();
        destination.puppetmaster_triggers.arrive();
        let destination_host = station(destination.clone());
        let destination = capture(&destination_host, destination.clone());
        let profile = Profile::new(
            if action == 466 {
                "PaxTravelWind"
            } else {
                "PaxTravelFire"
            }
            .into(),
        )
        .unwrap();
        let first = Journal::new(&profile, outgoing.clone()).unwrap();
        let arrived = first.arrive(outgoing.clone(), destination.clone()).unwrap();
        let mut expected = outgoing.puppetmaster_triggers;
        expected.arrive();
        assert_eq!(arrived.puppetmaster_triggers, expected);
        assert_eq!(arrived.pets.player().hp(), before.pets.player().hp());
        assert_eq!(arrived.pets.player().mp(), before.pets.player().mp());
        assert_eq!(arrived.pets.player().tp(), before.pets.player().tp());
        assert!(!arrived.pets.player().placed());
        let root = temporary("finite-travel");
        let store = Store::new(&root, &profile).unwrap();
        store.commit(None, &first).unwrap();
        let traveled = first.travel(outgoing.clone(), arrived.clone()).unwrap();
        store.commit(Some(first.revision()), &traveled).unwrap();
        let continued = store.load().unwrap().unwrap();
        assert_eq!(continued.active(), arrived);
        let mut resumed = station(continued.active());
        step(&mut resumed, 1);
        let after = resumed.state().puppetmaster_triggers.player;
        let expected = before.puppetmaster_triggers.player;
        assert_eq!(after.blink_rng, expected.blink_rng);
        assert_eq!(
            after.spikes_recast,
            expected.spikes_recast.saturating_sub(1)
        );
        assert_eq!(
            after.replicator_recast,
            expected.replicator_recast.saturating_sub(1)
        );
        assert_eq!(
            after.spikes_duration,
            expected.spikes_duration.saturating_sub(1)
        );
        assert_eq!(after.spikes_power, expected.spikes_power);
        assert_eq!(
            resumed.state().puppetmaster_effects.player.shadows,
            before.puppetmaster_effects.player.shadows
        );
        assert_eq!(
            resumed.state().pets.player().mp(),
            before.pets.player().mp()
        );
        assert!(after.wind.is_none());
        assert!(after.spikes.is_none());
        assert!(resumed.state().pets.player().pending().is_none());
        let saved = capture(&resumed, arrived);
        let checkpointed = continued.checkpoint(saved.clone()).unwrap();
        store
            .commit(Some(continued.revision()), &checkpointed)
            .unwrap();
        let second = station(store.load().unwrap().unwrap().active());
        assert_eq!(
            second.state().puppetmaster_triggers,
            saved.puppetmaster_triggers
        );
        assert_eq!(
            second.state().puppetmaster_effects,
            saved.puppetmaster_effects
        );
        assert_eq!(second.state().pets.player().mp(), saved.pets.player().mp());
        assert!(second.state().puppetmaster_triggers.player.wind.is_none());
        assert!(second.state().puppetmaster_triggers.player.spikes.is_none());
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn puppetmaster_triggers_real_enemy_melee_advances_blink_rng_then_disk_continue_uses_that_exact_stream(
) {
    let mut host = deployed_at_level(&[2411], Ability::WindManeuver, true, 1);
    let paid = wait_pending(&mut host, 466);
    step(
        &mut host,
        usize::from(paid.pets.player().pending().unwrap().remaining),
    );
    assert_eq!(host.state().puppetmaster_effects.player.shadows, 2);
    let initial_rng = host.state().puppetmaster_triggers.player.blink_rng;
    // The private fixture places the real target within the actual native
    // enemy's melee reach; the ordinary producer owns hit, damage and Blink RNG.
    let enemy = 0x01064007;
    let enemy_position = host.state().area_motion.pose(enemy).unwrap().position;
    let mut cp = host.checkpoint();
    assert_eq!(cp.pets.player().level(), 1);
    let round = cp.practice.unwrap();
    assert!(round.active() && round.enemy_hp > 0);
    let source = world_core::physical::enemy(host.state(), round);
    assert!(source.level >= cp.pets.player().level());
    assert!(source.damage > 0);
    assert!(cp
        .pets
        .player_mut()
        .set_position(enemy_position + glam::Vec3::X, 0.));
    // This private recipient fixture establishes a strict actual PET hate
    // winner, leaving the ordinary source's hit/damage and Blink draws intact.
    cp.enmity = Default::default();
    cp.pets.player_mut().enmity_claim(enemy, 1000, 0).unwrap();
    assert!(cp.pets.player().enmity_score(enemy) > 0);
    assert!(cp.pets.player().position().distance(enemy_position) <= 2.5);
    host.restore(cp.clone()).unwrap();
    for _ in 0..1200 {
        step(&mut host, 1);
        if host.state().puppetmaster_triggers.player.blink_rng != initial_rng {
            break;
        }
    }
    let used = capture(&host, paid.clone());
    assert!(used.pets.player().alive());
    assert_ne!(
        used.puppetmaster_triggers.player.blink_rng, initial_rng,
        "actual native enemy hit must reach the Blink classifier"
    );
    assert!((1..=2).contains(&used.puppetmaster_effects.player.shadows));
    let root = temporary("used-blink-rng");
    let store = SaveStore::new(&root, used.zone);
    store.write(used.clone()).unwrap();
    assert_eq!(store.read().unwrap(), used.clone());
    let mut direct = crate::beastmaster_record_tests::source_authority(used.clone(), true);
    let mut continued =
        crate::beastmaster_record_tests::source_authority(store.read().unwrap(), true);
    assert_eq!(
        continued.state().puppetmaster_triggers.player.blink_rng,
        used.puppetmaster_triggers.player.blink_rng
    );
    step(&mut direct, 60);
    step(&mut continued, 60);
    let completed = capture(&continued, used.clone());
    assert_eq!(completed.clone(), capture(&direct, used.clone()));
    store.write(completed.clone()).unwrap();
    let second = crate::beastmaster_record_tests::source_authority(store.read().unwrap(), true);
    assert_eq!(
        second.state().puppetmaster_triggers,
        completed.puppetmaster_triggers
    );
    assert_eq!(
        second.state().puppetmaster_effects,
        completed.puppetmaster_effects
    );
    fs::remove_dir_all(root).unwrap();
}
