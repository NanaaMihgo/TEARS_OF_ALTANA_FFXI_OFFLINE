//! Independent PFD131/115 compatibility, payment, lifetime and disk evidence.
//! Private fixtures keep PUP gated and do not establish earned acceptance.
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, PUPPETMASTER_FEEDBACK_SIZE, PUPPETMASTER_TRIGGERS_SIZE},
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
    puppetmaster_feedback as feedback,
    puppetmaster_rewards::Component,
};

static NEXT: AtomicU64 = AtomicU64::new(0);
fn temporary(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "ffxi-pfd-{label}-{}-{}",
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
fn old130() -> Snapshot {
    let mut saved = old129();
    assert!(saved.puppetmaster_triggers.adopt());
    saved.validate().unwrap();
    assert_eq!(&saved.encode()[8..12], &130u32.to_le_bytes());
    saved
}
fn explicit131(saved: Snapshot) -> Vec<u8> {
    let mut bytes = saved.encode();
    assert_eq!(bytes.len(), PUPPETMASTER_TRIGGERS_SIZE);
    bytes.truncate(bytes.len() - 8);
    bytes.extend(feedback::Field::default().encode());
    bytes.extend([0; 8]);
    bytes[8..12].copy_from_slice(&131u32.to_le_bytes());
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

fn deployed(attachments: &[u16], maneuver: Ability, low_hp: bool, adopted: bool) -> Authority {
    deployed_at_level(attachments, maneuver, low_hp, 15, adopted, false)
}
fn deployed_at_level(
    attachments: &[u16],
    maneuver: Ability,
    low_hp: bool,
    level: u8,
    adopted: bool,
    valoredge: bool,
) -> Authority {
    let mut saved = at_level(old129(), level, true);
    assert!(saved.puppetmaster_triggers.adopt());
    if adopted {
        assert!(saved.puppetmaster_feedback.adopt());
    }
    if valoredge {
        saved
            .puppetmaster_rewards
            .acquire_component(Component::ValoredgeKit)
            .unwrap();
        assert!({
            let portable_data = saved.data_mut();
            portable_data.puppetmaster.configure(
                world_core::puppetmaster::Head::Valoredge,
                world_core::puppetmaster::Frame::Valoredge,
                portable_data.puppetmaster_rewards.owned_heads(),
                portable_data.puppetmaster_rewards.owned_frames(),
                false,
            )
        }
        .unwrap());
    }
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
    saved.puppetmaster_feedback.arrive();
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
    if adopted {
        cp.puppetmaster_feedback.scene = cp.pets.player().scene();
        cp.puppetmaster_feedback.population = cp.pets.player().population();
        {
            let portable_data = cp.data_mut();
            portable_data.puppetmaster_feedback.player.bind(
                portable_data.pets.player(),
                portable_data.puppetmaster.assembly(),
            )
        };
    }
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
    for _ in 0..300 {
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
fn puppetmaster_feedback_quiet_explicit_adoption_requires_pax_and_changes_only_pfd_policy() {
    let mut host = station(old129());
    let before = host.checkpoint();
    assert!(host.state().puppetmaster_feedback_blocker().is_some());
    assert!(!send(&mut host, Command::AdoptPuppetmasterFeedback));
    assert_eq!(host.checkpoint(), before.clone());
    assert!(send(&mut host, Command::AdoptPuppetmasterTriggers));
    assert!(!host.state().puppetmaster_feedback.adopted());
    let mut old = capture(&host, old130());
    old.health.hp -= 1;
    if old.magic.mana > 0 {
        old.magic.mana -= 1;
    }
    host = station(old.clone());
    let before = capture(&host, old.clone());
    assert_eq!(host.state().puppetmaster_feedback_blocker(), None);
    assert!(send(&mut host, Command::AdoptPuppetmasterFeedback));
    let adopted = capture(&host, before.clone());
    let mut expected = before.clone();
    assert!(expected.puppetmaster_feedback.adopt());
    assert_eq!(
        adopted.clone(),
        expected.clone(),
        "quiet policy adoption cannot pay, refill, advance or reseed"
    );
    let previous = before.encode();
    let bytes = adopted.encode();
    assert_eq!(&bytes[8..12], &131u32.to_le_bytes());
    assert_eq!(bytes.len(), PUPPETMASTER_FEEDBACK_SIZE);
    assert_eq!(
        &bytes[12..PUPPETMASTER_TRIGGERS_SIZE - 8],
        &previous[12..PUPPETMASTER_TRIGGERS_SIZE - 8]
    );
    assert!(std::panic::catch_unwind(|| adopted.encode_extended(130)).is_err());
    let before = host.checkpoint();
    assert!(!send(&mut host, Command::AdoptPuppetmasterFeedback));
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
fn puppetmaster_feedback_fresh_paid_starter_adopts_all_policies_only_after_actual_payment() {
    let mut saved = at_level(old130(), 30, false);
    saved.puppetmaster_rewards = Default::default();
    saved.puppetmaster_effects = Default::default();
    saved.puppetmaster_triggers = Default::default();
    saved.puppetmaster_feedback = Default::default();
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
    assert!(!host.state().puppetmaster_feedback.adopted());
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
    assert!(paid.puppetmaster_feedback.adopted());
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
    let before = host.checkpoint();
    assert!(!send(
        &mut host,
        Command::AcquirePuppetmasterComponent(Component::Starter)
    ));
    assert_eq!(host.checkpoint(), before.clone());
}

#[test]
fn puppetmaster_feedback_all_visited_journal115_adoption_backup_cas_retry_and_second_continue_are_atomic(
) {
    let host = station(old130());
    let home = capture(&host, old130());
    let home_area = host.state().area.as_ref().unwrap().as_ref().clone();
    let mut destination = home.clone();
    destination.zone = 42;
    let field_host = crate::beastmaster_record_tests::source_authority(destination.clone(), true);
    let field_area = field_host.state().area.as_ref().unwrap().as_ref().clone();
    let destination = capture(&field_host, destination.clone());
    let areas = [home_area.clone(), field_area];
    let profile = Profile::new("PfdVisits".into()).unwrap();
    let first = Journal::new(&profile, home.clone()).unwrap();
    let arrived = first.arrive(home.clone(), destination.clone()).unwrap();
    let away = first.travel(home.clone(), arrived.clone()).unwrap();
    let returned = away.arrive(arrived.clone(), home.clone()).unwrap();
    let journal = away
        .travel(arrived, returned.clone())
        .unwrap()
        .first_commit();
    assert_eq!(journal.world_count(), 2);
    let root = temporary("journal115");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let original = fs::read(store.path()).unwrap();
    assert_eq!(&original[8..12], &114u32.to_le_bytes());
    assert!(journal
        .adopt_puppetmaster_feedback_from(returned.clone(), std::slice::from_ref(&home_area))
        .is_err());
    assert!(journal
        .adopt_puppetmaster_feedback_from(returned.clone(), &[home_area.clone(), home_area])
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), original);
    let candidate = journal
        .adopt_puppetmaster_feedback_from(returned.clone(), &areas)
        .unwrap()
        .unwrap();
    let competing = journal.checkpoint(returned).unwrap();
    store.commit(Some(journal.revision()), &competing).unwrap();
    let latest_original = fs::read(store.path()).unwrap();
    assert!(store.commit(Some(journal.revision()), &candidate).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), latest_original);
    assert!(store
        .adopt_puppetmaster_feedback(journal.revision(), &areas)
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), latest_original);
    let current = store.load().unwrap().unwrap();
    assert!(store
        .adopt_puppetmaster_feedback(current.revision(), &areas)
        .unwrap());
    let upgraded_bytes = fs::read(store.path()).unwrap();
    assert_eq!(&upgraded_bytes[8..12], &115u32.to_le_bytes());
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
        assert!(expected.puppetmaster_feedback.adopt());
        assert_eq!(
            after, expected,
            "adoption may change only the explicit policy flag"
        );
    }
    assert!(!store
        .adopt_puppetmaster_feedback(upgraded.revision(), &areas)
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
    assert!(next_world.puppetmaster_feedback.adopted());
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
fn puppetmaster_feedback_nonempty130_paid_pax_channel_and_empty131_preserve_exact_old_policy_twice()
{
    let mut host = deployed(&[2411], Ability::WindManeuver, true, false);
    let old = wait_pending(&mut host, 466);
    let original = old.encode();
    assert_eq!(&original[8..12], &130u32.to_le_bytes());
    assert!(old.puppetmaster_triggers.player.wind.is_some());
    assert!(old.puppetmaster_triggers.player.replicator_recast > 0);
    assert!(!old.puppetmaster_feedback.used());
    assert_eq!(Snapshot::decode(&original).unwrap().encode(), original);
    let explicit = explicit131(old.clone());
    assert_eq!(explicit.len(), PUPPETMASTER_FEEDBACK_SIZE);
    assert_eq!(explicit.len() - original.len(), feedback::RECORD_SIZE);
    assert_eq!(&explicit[..8], &original[..8]);
    assert_eq!(
        &explicit[12..PUPPETMASTER_TRIGGERS_SIZE - 8],
        &original[12..original.len() - 8]
    );
    assert_eq!(Snapshot::decode(&explicit).unwrap(), old.clone());
    assert_eq!(Snapshot::decode(&explicit).unwrap().encode(), original);
    let root = temporary("old-live-channel");
    let store = SaveStore::new(&root, old.zone);
    store.write(old.clone()).unwrap();
    let first = store.read().unwrap();
    store.write(first).unwrap();
    let second = store.read().unwrap();
    assert_eq!(second.encode(), original);
    let mut resumed = crate::beastmaster_record_tests::source_authority(second, true);
    let ticks = usize::from(old.pets.player().pending().unwrap().remaining);
    step(&mut host, ticks);
    step(&mut resumed, ticks);
    assert_eq!(host.checkpoint(), resumed.checkpoint());
    assert!(!resumed.state().puppetmaster_feedback.adopted());
    assert_eq!(resumed.state().puppetmaster_effects.player.shadows, 2);
    assert!(world_core::job_access::capabilities(Job::Puppetmaster).complete());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_feedback_canonical_tail_checks_survive_recomputed_outer_checksum() {
    assert_eq!(feedback::RECORD_SIZE, 4096);
    let mut host = station(old130());
    assert!(send(&mut host, Command::AdoptPuppetmasterFeedback));
    let saved = capture(&host, old130());
    let bytes = saved.encode();
    let offset = PUPPETMASTER_TRIGGERS_SIZE - 8;
    for at in [offset, offset + 4, offset + 8, offset + 63, offset + 4095] {
        let mut corrupt = bytes.clone();
        corrupt[at] ^= 0x80;
        rehash(&mut corrupt);
        assert!(Snapshot::decode(&corrupt).is_err(), "corrupt PFD byte {at}");
    }
    let mut downgraded = bytes.clone();
    downgraded[8..12].copy_from_slice(&130u32.to_le_bytes());
    rehash(&mut downgraded);
    assert!(Snapshot::decode(&downgraded).is_err());
    assert!(Snapshot::decode(&bytes[..bytes.len() - 1]).is_err());
    assert!(std::panic::catch_unwind(|| saved.encode_extended(130)).is_err());
}

#[test]
fn puppetmaster_feedback_moving_or_live_pet_refusal_is_atomic() {
    let mut host = station(at_level(old130(), 15, true));
    assert!(send(
        &mut host,
        Command::Input {
            movement: glam::Vec2::X,
            yaw: 0.
        }
    ));
    let before = host.checkpoint();
    assert!(!send(&mut host, Command::AdoptPuppetmasterFeedback));
    assert_eq!(host.checkpoint(), before.clone());
    let mut host = deployed(&[2411], Ability::WindManeuver, true, false);
    let before = host.checkpoint();
    assert!(!send(&mut host, Command::AdoptPuppetmasterFeedback));
    assert_eq!(host.checkpoint(), before.clone());
}

#[test]
fn puppetmaster_feedback_actual_legacy_cure_channel_survives_two_disk_continues_and_requires_lifetime_receipt(
) {
    let mut host = deployed(&[], Ability::LightManeuver, true, true);
    let paid = wait_pending(&mut host, 420);
    assert_eq!(paid.pets.player().pending().unwrap().paid_mp, 8);
    assert_eq!(
        paid.puppetmaster_feedback.player.channel.unwrap().action,
        420
    );
    assert!(paid.puppetmaster_feedback.player.pending.is_none());
    let root = temporary("paid-legacy-cure");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    let first = store.read().unwrap();
    store.write(first).unwrap();
    let second = store.read().unwrap();
    assert_eq!(second, paid.clone());
    let mut resumed = crate::beastmaster_record_tests::source_authority(second.clone(), true);
    let mp = second.pets.player().mp();
    let ticks = usize::from(second.pets.player().pending().unwrap().remaining);
    step(&mut host, ticks);
    step(&mut resumed, ticks);
    assert_eq!(host.checkpoint(), resumed.checkpoint());
    assert_eq!(resumed.state().pets.player().mp(), mp);
    assert!(resumed
        .state()
        .puppetmaster_feedback
        .player
        .channel
        .is_none());
    let mut forged = paid.clone();
    forged.puppetmaster_feedback.player.channel = None;
    let mut bytes = paid.encode();
    bytes[PUPPETMASTER_TRIGGERS_SIZE - 8..PUPPETMASTER_FEEDBACK_SIZE - 8]
        .copy_from_slice(&forged.puppetmaster_feedback.encode());
    rehash(&mut bytes);
    fs::write(&store.path, &bytes).unwrap();
    assert!(
        store.read().is_err(),
        "a valid old PUP/PET cure pair cannot omit its PFD lifetime channel"
    );
    assert_eq!(fs::read(&store.path).unwrap(), bytes);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_feedback_actual_all_tp_fire_receipt_disk_continue_and_aligned_lifetime_forgery() {
    let mut host = deployed_at_level(
        &[2409, 2240, 2353],
        Ability::FireManeuver,
        false,
        15,
        true,
        true,
    );
    let mut cp = host.checkpoint();
    assert_eq!(cp.pets.player_mut().grant_tp(2500), 2500);
    host.restore(cp.clone()).unwrap();
    let paid = wait_pending(&mut host, 405);
    let receipt = paid.puppetmaster_feedback.player.pending.unwrap();
    assert_eq!(receipt.tp, 2500);
    assert_eq!(receipt.fire, 1);
    assert_eq!(receipt.optic, 2);
    assert_eq!(paid.pets.player().tp(), 0);
    assert_eq!(paid.puppetmaster.player.stacks(0), 0);
    assert!(paid.puppetmaster.player.pending.is_none());
    assert!(paid.puppetmaster_effects.player.augment.is_none());
    assert!(paid.puppetmaster_feedback.player.channel.is_none());
    let root = temporary("paid-native-ws");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    let first = store.read().unwrap();
    store.write(first).unwrap();
    let second = store.read().unwrap();
    assert_eq!(second, paid.clone());
    let mut resumed = crate::beastmaster_record_tests::source_authority(second.clone(), true);
    let mut interrupted = crate::beastmaster_record_tests::source_authority(paid.clone(), true);
    assert!(send(
        &mut interrupted,
        Command::UsePuppetmasterAbility(Ability::Retrieve)
    ));
    assert!(interrupted.state().pets.player().pending().is_none());
    assert!(interrupted
        .state()
        .puppetmaster_feedback
        .player
        .pending
        .is_none());
    assert_eq!(interrupted.state().pets.player().tp(), 0);
    assert_eq!(interrupted.state().puppetmaster.player.stacks(0), 0);
    assert_eq!(
        interrupted
            .state()
            .puppetmaster_feedback
            .player
            .decision_clock,
        paid.puppetmaster_feedback.player.decision_clock
    );
    let ticks = usize::from(second.pets.player().pending().unwrap().remaining);
    step(&mut host, ticks);
    step(&mut resumed, ticks);
    assert_eq!(host.checkpoint(), resumed.checkpoint());
    assert!(host.state().puppetmaster_feedback.player.pending.is_none());
    assert_eq!(host.state().puppetmaster.player.stacks(0), 0);
    let mut forged = paid.clone();
    forged
        .puppetmaster_feedback
        .player
        .pending
        .as_mut()
        .unwrap()
        .key
        .epoch += 1;
    let mut bytes = paid.encode();
    bytes[PUPPETMASTER_TRIGGERS_SIZE - 8..PUPPETMASTER_FEEDBACK_SIZE - 8]
        .copy_from_slice(&forged.puppetmaster_feedback.encode());
    rehash(&mut bytes);
    fs::write(&store.path, &bytes).unwrap();
    assert!(store.read().is_err());
    assert_eq!(fs::read(&store.path).unwrap(), bytes);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_feedback_actual_retreat_departure_travel_and_second_disk_continue_cancel_only_local_history(
) {
    let mut host = deployed(&[2411], Ability::WindManeuver, true, true);
    // The fight ends at the home range, which this small floor holds.
    host.set_chase_range(0.);
    let paid = wait_pending(&mut host, 466);
    assert!(paid.puppetmaster_feedback.player.channel.is_some());
    step(
        &mut host,
        usize::from(paid.pets.player().pending().unwrap().remaining),
    );
    assert_eq!(host.state().puppetmaster_effects.player.shadows, 2);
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
    assert!(before.puppetmaster_feedback.next_epoch > 1);
    assert!(
        before
            .puppetmaster_feedback
            .cells
            .iter()
            .all(|c| c.key.is_none()),
        "last active encounter retirement clears friendly and enemy cells"
    );
    let outgoing = host.pet_departure_checkpoint().unwrap();
    assert_eq!(
        host.checkpoint(),
        before.clone(),
        "departure preflight must not mutate the live character"
    );
    assert!(outgoing.puppetmaster_feedback.player.pending.is_none());
    assert!(outgoing.puppetmaster_feedback.player.channel.is_none());
    assert_eq!(
        outgoing.puppetmaster_feedback.player.decision_clock,
        before.puppetmaster_feedback.player.decision_clock
    );
    assert_eq!(
        outgoing.puppetmaster_feedback.next_epoch,
        before.puppetmaster_feedback.next_epoch
    );
    host.preflight_restore(outgoing.clone()).unwrap();
    let outgoing =
        crate::snapshot_checkpoint(&(outgoing.clone()), 42, crate::saved_camera(&(old130())));
    outgoing.validate().unwrap();
    let mut destination = outgoing.clone();
    destination.zone = world_core::campaign::SOUTHERN_SAN_DORIA;
    destination.pets.arrive();
    destination.puppetmaster.arrive();
    destination.puppetmaster_effects.arrive();
    destination.puppetmaster_triggers.arrive();
    destination.puppetmaster_feedback.arrive();
    let destination_host = station(destination.clone());
    let destination = capture(&destination_host, destination.clone());
    let profile = Profile::new("PfdTravel".into()).unwrap();
    let journal = Journal::new(&profile, outgoing.clone()).unwrap();
    let arrived = journal
        .arrive(outgoing.clone(), destination.clone())
        .unwrap();
    let mut expected = outgoing.puppetmaster_feedback;
    expected.arrive();
    assert_eq!(arrived.puppetmaster_feedback, expected);
    assert_eq!(arrived.pets.player().hp(), outgoing.pets.player().hp());
    assert_eq!(arrived.pets.player().mp(), outgoing.pets.player().mp());
    assert_eq!(arrived.pets.player().tp(), outgoing.pets.player().tp());
    assert_eq!(arrived.puppetmaster_effects.player.shadows, 2);
    let root = temporary("real-travel");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let transaction = journal.travel(outgoing.clone(), arrived.clone()).unwrap();
    store
        .commit(Some(journal.revision()), &transaction)
        .unwrap();
    let first = store.load().unwrap().unwrap();
    assert_eq!(first.active(), arrived);
    let mut resumed = station(first.active());
    step(&mut resumed, 1);
    assert_eq!(
        resumed.state().puppetmaster_feedback.next_epoch,
        expected.next_epoch
    );
    assert_eq!(
        resumed.state().puppetmaster_feedback.discovered,
        expected.discovered
    );
    assert_eq!(
        resumed.state().puppetmaster_feedback.player.decision_clock,
        expected.player.decision_clock.saturating_sub(1)
    );
    assert!(resumed
        .state()
        .puppetmaster_feedback
        .cells
        .iter()
        .all(|c| c.key.is_none()));
    assert!(resumed.state().pets.player().pending().is_none());
    assert_eq!(resumed.state().puppetmaster_effects.player.shadows, 2);
    let saved = capture(&resumed, arrived);
    let checkpointed = first.checkpoint(saved.clone()).unwrap();
    store.commit(Some(first.revision()), &checkpointed).unwrap();
    let second = station(store.load().unwrap().unwrap().active());
    assert_eq!(
        second.state().puppetmaster_feedback,
        saved.puppetmaster_feedback
    );
    assert_eq!(
        second.state().puppetmaster_triggers,
        saved.puppetmaster_triggers
    );
    assert_eq!(second.state().pets.player().mp(), saved.pets.player().mp());
    fs::remove_dir_all(root).unwrap();
}
