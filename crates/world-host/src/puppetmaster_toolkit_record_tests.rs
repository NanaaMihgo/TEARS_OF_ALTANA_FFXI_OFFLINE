//! Parent-owned PTK134/118 compatibility and authentic disk Continue evidence.
use super::puppetmaster_damage_record_tests::{
    at_level, capture, old132, rehash, send, station, step, temporary,
};
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, PUPPETMASTER_DAMAGE_SIZE, PUPPETMASTER_TOOLKIT_SIZE},
};
use std::fs;
use world_core::{
    authority::{Authority, Command},
    jobs::Job,
    puppetmaster::Ability,
    puppetmaster_rewards::Component,
    puppetmaster_toolkit as ptk,
};
fn old133() -> Snapshot {
    let mut s = old132();
    assert!(s.puppetmaster_damage.adopt());
    s.validate().unwrap();
    assert_eq!(&s.encode()[8..12], &133u32.to_le_bytes());
    s
}

#[test]
fn puppetmaster_toolkit_save134_appends_complete133_without_losing_progress_or_accepting_corrupt_policy(
) {
    let before = old133();
    let old = before.encode();
    let mut saved = before.clone();
    assert!(saved.puppetmaster_toolkit.adopt());
    saved.validate().unwrap();
    let bytes = saved.encode();
    assert_eq!(bytes.len(), PUPPETMASTER_TOOLKIT_SIZE);
    assert_eq!(&bytes[8..12], &134u32.to_le_bytes());
    assert_eq!(
        &bytes[12..PUPPETMASTER_DAMAGE_SIZE - 8],
        &old[12..old.len() - 8]
    );
    assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
    assert_eq!(Snapshot::decode(&old).unwrap(), before.clone());
    for offset in [
        PUPPETMASTER_DAMAGE_SIZE - 8,
        PUPPETMASTER_DAMAGE_SIZE,
        PUPPETMASTER_DAMAGE_SIZE + 7,
        bytes.len() - 9,
    ] {
        let mut bad = bytes.clone();
        bad[offset] ^= 0x40;
        rehash(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "offset{offset}");
    }
    assert!(std::panic::catch_unwind(|| saved.encode_extended(133)).is_err());
}

#[test]
fn puppetmaster_toolkit_zero134_is_readable_and_does_not_adopt_or_mutate_a_genuine133() {
    let saved = old133();
    let old = saved.encode();
    let mut bytes = old[..old.len() - 8].to_vec();
    bytes.extend(ptk::Field::default().encode());
    bytes.extend([0; 8]);
    bytes[8..12].copy_from_slice(&134u32.to_le_bytes());
    rehash(&mut bytes);
    let read = Snapshot::decode(&bytes).unwrap();
    assert_eq!(read.clone(), saved.clone());
    assert!(!read.puppetmaster_toolkit.adopted());
    assert_eq!(read.encode(), old);
}

#[test]
fn puppetmaster_toolkit_all_visited_journal118_adoption_backup_cas_retry_and_second_continue_are_atomic(
) {
    let host = station(old133());
    let home = capture(&host, old133());
    let home_area = host.state().area.as_ref().unwrap().as_ref().clone();
    let mut destination = home.clone();
    destination.zone = 42;
    let field_host = crate::beastmaster_record_tests::source_authority(destination.clone(), true);
    let field_area = field_host.state().area.as_ref().unwrap().as_ref().clone();
    let destination = capture(&field_host, destination.clone());
    let areas = [home_area.clone(), field_area];
    let profile = Profile::new("PtkVisits".into()).unwrap();
    let first = Journal::new(&profile, home.clone()).unwrap();
    let arrived = first.arrive(home.clone(), destination.clone()).unwrap();
    let away = first.travel(home.clone(), arrived.clone()).unwrap();
    let returned = away.arrive(arrived.clone(), home.clone()).unwrap();
    let journal = away
        .travel(arrived, returned.clone())
        .unwrap()
        .first_commit();
    assert_eq!(journal.world_count(), 2);
    let root = temporary("journal118");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let original = fs::read(store.path()).unwrap();
    assert_eq!(&original[8..12], &117u32.to_le_bytes());
    assert!(journal
        .adopt_puppetmaster_toolkit_from(returned.clone(), std::slice::from_ref(&home_area))
        .is_err());
    assert!(journal
        .adopt_puppetmaster_toolkit_from(returned.clone(), &[home_area.clone(), home_area])
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), original);
    let candidate = journal
        .adopt_puppetmaster_toolkit_from(returned.clone(), &areas)
        .unwrap()
        .unwrap();
    let competing = journal.checkpoint(returned).unwrap();
    store.commit(Some(journal.revision()), &competing).unwrap();
    let latest_original = fs::read(store.path()).unwrap();
    assert!(store.commit(Some(journal.revision()), &candidate).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), latest_original);
    assert!(store
        .adopt_puppetmaster_toolkit(journal.revision(), &areas)
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), latest_original);
    let current = store.load().unwrap().unwrap();
    assert!(store
        .adopt_puppetmaster_toolkit(current.revision(), &areas)
        .unwrap());
    let upgraded_bytes = fs::read(store.path()).unwrap();
    assert_eq!(&upgraded_bytes[8..12], &118u32.to_le_bytes());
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
        assert!(expected.puppetmaster_toolkit.adopt());
        assert_eq!(
            after, expected,
            "adoption may change only the explicit policy flag"
        );
    }
    assert!(!store
        .adopt_puppetmaster_toolkit(upgraded.revision(), &areas)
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
    assert!(next_world.puppetmaster_toolkit.adopted());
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

pub(super) fn native_healing_pending() -> (Authority, Snapshot) {
    use world_core::{
        inventory::Item,
        loadout::Slot,
        puppetmaster::{Frame, Head},
    };
    let mut saved = at_level(old133(), 75, true);
    saved.puppetmaster_toolkit.adopt();
    saved
        .puppetmaster_rewards
        .acquire_component(Component::ValoredgeKit)
        .unwrap();
    saved
        .puppetmaster_rewards
        .acquire_component(Component::SharpshotKit)
        .unwrap();
    saved
        .puppetmaster_rewards
        .acquire_component(Component::StormwakerKit)
        .unwrap();
    saved
        .puppetmaster_rewards
        .acquire_component(Component::SoulsootherHead)
        .unwrap();
    {
        let portable_data = saved.data_mut();
        portable_data.puppetmaster.configure(
            Head::Soulsoother,
            Frame::Stormwaker,
            portable_data.puppetmaster_rewards.owned_heads(),
            portable_data.puppetmaster_rewards.owned_frames(),
            false,
        )
    }
    .unwrap();
    for _ in 0..325 {
        saved.puppetmaster.award_skill(2, 75);
    }
    saved.inventory.add(Item::Animator, 1);
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .inventory
            .equip_slot(Slot::Range, Some(Item::Animator), portable_data.career)
    });
    saved.health.hp = 1;
    saved.validate().unwrap();
    let mut host = station(saved.clone());
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    for _ in 0..1300 {
        step(&mut host, 1);
        if host.state().puppetmaster_toolkit.player.pending.is_some() {
            let paid = capture(&host, saved.clone());
            paid.validate().unwrap();
            return (host, paid.clone());
        }
    }
    panic!("Native Soulsoother must admit a real affordable idle Cure");
}

#[test]
fn puppetmaster_toolkit_real_idle_paid_cure_continues_twice_and_heals_once_without_repayment() {
    let (mut host, paid) = native_healing_pending();
    let r = paid.puppetmaster_toolkit.player.pending.unwrap();
    assert_eq!(
        r.spell,
        ptk::NativeSpell::Common(world_core::spellbook::Spell::CureV)
    );
    assert!(r.paid_mp > 0);
    assert!(r.rng_after > 0);
    assert_eq!(paid.puppetmaster.player.pending, None);
    assert_eq!(paid.puppetmaster_circuits.player.pending, None);
    let root = temporary("toolkit-native-cure");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    let first = store.read().unwrap();
    store.write(first).unwrap();
    let second = store.read().unwrap();
    assert_eq!(paid, second);
    let mut resumed = station(second);
    let mp = paid.pets.player().mp();
    let ticks = usize::from(paid.pets.player().pending().unwrap().remaining);
    step(&mut host, ticks);
    step(&mut resumed, ticks);
    assert_eq!(host.checkpoint(), resumed.checkpoint());
    assert!(resumed.state().health.hp > paid.health.hp);
    assert_eq!(resumed.state().pets.player().mp(), mp);
    assert!(resumed
        .state()
        .puppetmaster_toolkit
        .player
        .pending
        .is_none());
    let after = capture(&resumed, paid);
    store.write(after.clone()).unwrap();
    let mut third = station(store.read().unwrap());
    step(&mut resumed, 180);
    step(&mut third, 180);
    assert_eq!(resumed.checkpoint(), third.checkpoint());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_toolkit_cancelled_paid_cure_cannot_resolve_after_deactivate_and_disk_continue() {
    let (mut host, paid) = native_healing_pending();
    let paid_mp = paid.pets.player().mp();
    let hp = paid.health.hp;
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Deactivate)
    ));
    assert!(!host.state().pets.player().present());
    assert_eq!(host.state().health.hp, hp);
    let saved = capture(&host, paid.clone());
    saved.validate().unwrap();
    let root = temporary("toolkit-cancel");
    let store = SaveStore::new(&root, saved.zone);
    store.write(saved.clone()).unwrap();
    let mut resumed = station(store.read().unwrap());
    step(&mut resumed, 180);
    assert_eq!(resumed.state().health.hp, hp);
    assert!(paid_mp < paid.pets.player().caps().mp);
    assert!(resumed
        .state()
        .puppetmaster_toolkit
        .player
        .pending
        .is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_toolkit_genuine_untrained_pdm_cannot_adopt_shared_rules_or_new_toolkit_implicitly()
{
    let mut saved = super::puppetmaster_damage_record_tests::minimal132_without_shared_combat();
    assert!(saved.puppetmaster_damage.adopt());
    saved.validate().unwrap();
    let mut host = station(saved.clone());
    let before = host.checkpoint();
    assert_eq!(
        host.state().puppetmaster_toolkit_blocker(),
        Some("Adopt shared combat, control magic and status rules first")
    );
    assert!(!send(&mut host, Command::AdoptPuppetmasterToolkit));
    assert_eq!(before.clone(), host.checkpoint());
    assert!(!host.state().tactical.skills.enabled());
    assert!(!host.state().afflictions.enabled());
    assert!(!host.state().puppetmaster_toolkit.adopted());
}
