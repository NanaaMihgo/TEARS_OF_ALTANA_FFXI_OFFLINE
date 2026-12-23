//! Host persistence proof for paid party abilities and local enemy enmity.
use crate::{
    identity::{Appearance, CharacterEntry, Profile},
    journal::{Journal, Store},
    save::{self, Snapshot},
    Host,
};
use std::{path::PathBuf, sync::Arc};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
    party_abilities::Ability,
};
const TARGET: u32 = world_core::field_magic::ACTORS[0];
const SHOP: u32 = world_core::progression_gear::WEAPON_SUPPLIER;
struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self(std::env::temp_dir().join(format!(
            "ffxi-eab-host-{}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        )))
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.7,
        pitch: 0.35,
        distance: 6.,
    }
}
fn area(scene: u64) -> Definition {
    Definition::new_with_spawn(
        Binding {
            scene,
            area_ordinal: 120,
            entity_slot: 6964,
            entity_source: 91,
            area_source: 92,
        },
        vec![
            Actor {
                id: TARGET,
                source_row: 1,
                name: "Fixture opponent".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            },
            Actor {
                id: SHOP,
                source_row: 2,
                name: "Fixture supplier".into(),
                home: glam::Vec3::new(1., 0., 1.5),
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            },
        ],
        glam::Vec3::new(0., 0., 1.5),
    )
    .unwrap()
}
fn authority(area: &Definition, enabled: bool) -> Authority {
    let shop = world_core::area_shop::Definition::new(
        area,
        SHOP,
        world_core::family_weapons::offers().unwrap(),
    )
    .unwrap();
    Authority::new_area(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        glam::Vec2::ZERO,
        area.binding().scene,
        Arc::new(area.clone()),
    )
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_race_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap()
    .with_party_ability_content(enabled)
    .unwrap()
    .with_area_shop(Arc::new(shop))
    .unwrap()
}
fn fresh(area: &Definition, enabled: bool) -> (Temporary, CharacterEntry, Host, save::SaveStore) {
    let root = Temporary::new();
    let store = save::SaveStore::new(&root.0, area.binding().scene);
    let mut entry = CharacterEntry::load(&root.0);
    let mut host = Host::new(authority(area, enabled), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Weapons".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    host.without_kept_items();
    (root, entry, host, store)
}
fn sample(area: &Definition) -> Snapshot {
    let (_root, _entry, mut host, _store) = fresh(area, false);
    let mut cp = host.checkpoint();
    {
        let portable_data = cp.data_mut();
        portable_data.party_battle.race_attributes.adopt(
            portable_data.career,
            portable_data.inventory,
            portable_data.party_battle.attributes,
            world_core::attributes::Race::Hume,
            true,
        )
    }
    .unwrap();
    cp.health.hp = 17;
    host.authority.restore(cp.clone()).unwrap();
    crate::snapshot(host.state(), area.binding().scene, camera())
}
fn profile() -> Profile {
    Profile::with_starting_job("Weapons".into(), Appearance::Default, Some(Job::Warrior)).unwrap()
}
fn checksum(bytes: &mut [u8]) {
    let end = bytes.len() - 8;
    let sum = save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&sum.to_le_bytes());
}
fn send(host: &mut Host, command: Command) -> bool {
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

#[test]
fn eab1_save98_preserves97_prefix_and_rejects_strict_tail_and_dependencies() {
    let old = sample(&area(42));
    let previous = old.encode();
    assert_eq!(previous[8..12], 97u32.to_le_bytes());
    let mut adopted = old.clone();
    assert!({
        let portable_data = adopted.data_mut();
        portable_data.party_abilities.adopt(
            portable_data.career,
            portable_data.party_battle.physical,
            portable_data.tactical.abilities,
            true,
        )
    }
    .unwrap());
    let bytes = adopted.encode();
    assert_eq!(bytes.len(), save::ENMITY_SIZE);
    assert_eq!(bytes[8..12], 98u32.to_le_bytes());
    let mut prefix = bytes[..save::WEAPON_SKILLS_SIZE - 8].to_vec();
    prefix[8..12].copy_from_slice(&97u32.to_le_bytes());
    assert_eq!(prefix, previous[..save::WEAPON_SKILLS_SIZE - 8]);
    assert_eq!(Snapshot::decode(&bytes).unwrap(), adopted.clone());
    assert_eq!(Snapshot::decode(&previous).unwrap().encode(), previous);
    assert!(std::panic::catch_unwind(|| adopted.encode_extended(97)).is_err());
    for offset in [0, 4, 8, 16, 24, 38, 40, 43, 95] {
        let mut bad = bytes.clone();
        bad[save::WEAPON_SKILLS_SIZE - 8 + offset] ^= 128;
        checksum(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "book {offset}");
    }
    for offset in [0, 4, 8, 16, 24, 32, 471] {
        let mut bad = bytes.clone();
        bad[save::PARTY_ABILITIES_SIZE - 8 + offset] ^= 128;
        checksum(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "enmity {offset}");
    }
    // Source level is part of the paid buff snapshot, independent of the
    // recipient's current job. A benched or changed-job recipient keeps it.
    let mut buffed = adopted.clone();
    buffed.party_abilities.warcry(0, 37).unwrap();
    assert_eq!(Snapshot::decode(&buffed.encode()).unwrap(), buffed.clone());
    assert_eq!(buffed.party_abilities.source_level(0), 37);
    let mut invalid_recipient = buffed.clone();
    invalid_recipient.party_abilities.warcry(6, 75).unwrap();
    assert!(invalid_recipient.validate().is_err());
    let mut knocked_out = buffed.clone();
    knocked_out.health.hp = 0;
    assert!(knocked_out.validate().is_err());
    let mut bad = adopted.clone();
    bad.tactical.abilities = Default::default();
    assert!(bad.validate().is_err());
    let mut bad = adopted.clone();
    bad.party_battle.physical = Default::default();
    assert!(bad.validate().is_err());
    let mut actual = authority(&area(42), false);
    let before = actual.checkpoint();
    assert!(actual
        .restore(crate::checkpoint(&(adopted.clone())))
        .is_err());
    assert_eq!(actual.checkpoint(), before.clone());
    let mut future = bytes.clone();
    future[8..12].copy_from_slice(&99u32.to_le_bytes());
    checksum(&mut future);
    assert!(Snapshot::decode(&future).is_err());
    let mut unclaimed = adopted.clone();
    {
        let portable_data = unclaimed.data_mut();
        portable_data
            .enmity
            .claim(TARGET, 0, 1, 0, 42, portable_data.area_identity)
    }
    .unwrap();
    assert!(
        unclaimed.validate().is_err(),
        "idle record cannot invent an active enemy"
    );
}
#[test]
fn eab1_allvisited_backup_cas_idempotence_no_grants_and_revision_bounds() {
    let areas = [area(42), area(43)];
    let old = sample(&areas[0]);
    let journal = Journal::new(&profile(), old.clone()).unwrap();
    let world =
        crate::snapshot_checkpoint(&(authority(&areas[1], false).checkpoint()), 43, camera());
    let arrival = journal.arrive(old.clone(), world.clone()).unwrap();
    let before = journal.travel(old.clone(), arrival).unwrap().first_commit();
    let root = Temporary::new();
    let store = Store::new(&root.0, &profile()).unwrap();
    store.commit(None, &before).unwrap();
    let original = std::fs::read(store.path()).unwrap();
    assert!(!old.party_abilities.enabled());
    assert!(store.adopt_party_abilities(1, &areas, false).is_err());
    assert!(store.adopt_party_abilities(1, &areas[..1], true).is_err());
    assert!(store
        .adopt_party_abilities(
            1,
            &[areas[0].clone(), areas[1].clone(), areas[1].clone()],
            true
        )
        .is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), original);
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        save::fingerprint(&original)
    ));
    std::fs::write(&backup, b"conflict").unwrap();
    assert!(store.adopt_party_abilities(1, &areas, true).is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), original);
    std::fs::remove_file(&backup).unwrap();
    assert!(store.adopt_party_abilities(1, &areas, true).unwrap());
    assert_eq!(std::fs::read(&backup).unwrap(), original);
    let upgraded = store.load().unwrap().unwrap();
    assert_eq!(upgraded.revision(), 2);
    assert_eq!(
        std::fs::read(store.path()).unwrap()[8..12],
        84u32.to_le_bytes()
    );
    for (old, new) in before.visited_worlds().zip(upgraded.visited_worlds()) {
        let mut normalized = new.clone();
        assert_eq!(new.party_abilities.buff_mask(), 0);
        assert_eq!(new.party_abilities.cooldown(Ability::Provoke), 0);
        normalized.party_abilities = Default::default();
        assert_eq!(normalized, old.clone());
    }
    let exact = std::fs::read(store.path()).unwrap();
    // Each record checksum is valid, but one inactive visit has silently lost
    // adoption. The outer integrity check must reject the mixed global policy.
    let mut mixed = exact.clone();
    let first = 48;
    mixed[first + save::WEAPON_SKILLS_SIZE - 8..first + save::PARTY_ABILITIES_SIZE - 8].fill(0);
    checksum(&mut mixed[first..first + save::ENMITY_SIZE]);
    checksum(&mut mixed);
    std::fs::write(store.path(), &mixed).unwrap();
    assert!(store.load().is_err());
    std::fs::write(store.path(), &exact).unwrap();
    assert!(!store.adopt_party_abilities(2, &areas, true).unwrap());
    assert!(store.adopt_party_abilities(1, &areas, true).is_err());
    let ticket = store.begin_restart().unwrap();
    assert!(store
        .restart(&ticket, &Journal::new(&profile(), old.clone()).unwrap())
        .is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), exact);
    let mut down = upgraded.active();
    down.party_abilities = Default::default();
    assert!(upgraded.checkpoint(down.clone()).is_err());
    for revision in [u64::MAX - 1, u64::MAX] {
        let mut bounded = original.clone();
        bounded[24..32].copy_from_slice(&revision.to_le_bytes());
        checksum(&mut bounded);
        std::fs::write(store.path(), &bounded).unwrap();
        if revision == u64::MAX {
            assert!(store.adopt_party_abilities(revision, &areas, true).is_err());
            assert_eq!(std::fs::read(store.path()).unwrap(), bounded);
        } else {
            assert!(store.adopt_party_abilities(revision, &areas, true).unwrap());
            assert_eq!(store.load().unwrap().unwrap().revision(), u64::MAX);
            assert!(!store.adopt_party_abilities(u64::MAX, &areas, true).unwrap());
        }
    }
}
#[test]
fn eab1_actual_paid_provoke_disk_continue_pause_and_global_travel() {
    let area = area(42);
    let (root, _entry, mut host, store) = fresh(&area, true);
    // The fight ends at the home range, which this small floor holds.
    host.set_chase_range(0.);
    assert!(host.state().party_abilities.enabled());
    let mut cp = host.checkpoint();
    let rules = world_core::job_content::rules_for(cp.career).unwrap();
    // Controlled earned level, with the same legal initializer used by play.
    // Restore first, then rest to the actual cap; adoption itself granted none.
    while cp.career.progress(Job::Warrior, rules).unwrap().level < 30 {
        cp.career.award(1000, rules).unwrap();
    }
    host.authority.restore(cp.clone()).unwrap();
    let mut cp = host.checkpoint();
    cp.health.hp = host.state().resource_caps().hp;
    host.authority.restore(cp.clone()).unwrap();
    let _ = send(&mut host, Command::SelectTarget(None));
    assert_eq!(host.state().selected_target, None);
    let unpaid = host.checkpoint();
    assert!(!send(
        &mut host,
        Command::UsePartyAbility {
            ability: Ability::Provoke,
            member: None
        }
    ));
    assert_eq!(host.checkpoint().party_abilities, unpaid.party_abilities);
    assert_eq!(host.checkpoint().enmity, unpaid.enmity);
    assert_eq!(host.checkpoint().tactical.skills, unpaid.tactical.skills);
    assert!(send(&mut host, Command::SelectTarget(Some(TARGET))));
    let before = host.checkpoint();
    assert!(send(
        &mut host,
        Command::UsePartyAbility {
            ability: Ability::Provoke,
            member: None
        }
    ));
    assert_eq!(
        host.state().party_abilities.cooldown(Ability::Provoke),
        1800
    );
    assert_eq!(host.state().enmity.entry(TARGET, 0), Some((2, 1800)));
    assert_eq!(host.state().tactical.skills, before.tactical.skills);
    assert_eq!(host.state().inventory, before.inventory);
    let saved = crate::snapshot(host.state(), 42, camera());
    host.save(&store, camera()).unwrap();
    let journal_path = host.character_save_path().unwrap().to_path_buf();
    let disk = std::fs::read(&journal_path).unwrap();
    let profile_bytes = std::fs::read(root.0.join("character.profile")).unwrap();
    let mut no_source = crate::transport::Client::shared_with_campaign(
        authority(&area, false),
        root.0.clone(),
        store.clone(),
        Arc::new(crate::connections::Graph::default()),
        false,
        Some(Campaign::SanDoria),
    )
    .unwrap();
    assert_eq!(
        no_source.enter("Ignored".into()).unwrap_err(),
        "Saved party ability policy requires complete content before fresh entry"
    );
    assert!(!no_source.entry().playing);
    assert_eq!(std::fs::read(&journal_path).unwrap(), disk);
    assert_eq!(
        std::fs::read(root.0.join("character.profile")).unwrap(),
        profile_bytes
    );
    drop(no_source);
    let mut resumed_entry = CharacterEntry::load(&root.0);
    let mut continued = Host::new(authority(&area, true), resumed_entry.gate(), store.clone());
    continued.continue_character(&mut resumed_entry).unwrap();
    assert_eq!(continued.checkpoint(), host.checkpoint());
    assert_eq!(std::fs::read(&journal_path).unwrap(), disk);
    store.write(saved.clone()).unwrap();
    assert_eq!(store.read().unwrap(), saved.clone());
    let mut unavailable = authority(&area, false);
    let untouched = unavailable.checkpoint();
    assert!(unavailable
        .restore(crate::checkpoint(&(saved.clone())))
        .is_err());
    assert_eq!(unavailable.checkpoint(), untouched.clone());
    let mut control = authority(&area, true);
    control.restore(host.checkpoint()).unwrap();
    for _ in 0..13 {
        continued.authority.advance(1. / 60.).unwrap();
        control.advance(1. / 60.).unwrap();
    }
    assert_eq!(continued.checkpoint(), control.checkpoint());
    assert!(send(&mut continued, Command::TogglePause));
    let paused = continued.checkpoint();
    for _ in 0..60 {
        continued.authority.advance(1. / 60.).unwrap();
    }
    assert_eq!(continued.checkpoint(), paused.clone());
    // Escape through real movement retires the local encounter. Merely stopping
    // autoattack cannot forgive the paid Provoke table.
    for _ in 0..600 {
        assert!(send(
            &mut host,
            Command::Input {
                movement: -glam::Vec2::X,
                yaw: 0.
            }
        ));
        host.advance(1. / 60.).unwrap();
        if host.state().practice.is_none_or(|r| !r.active()) {
            break;
        }
    }
    assert_eq!(
        host.state().practice.unwrap().outcome,
        world_core::practice::Outcome::Stopped
    );
    assert!(host.state().enmity.is_empty());
    let mut retired = crate::snapshot(host.state(), 42, camera());
    let remaining = retired.party_abilities.cooldown(Ability::Provoke);
    assert!(remaining > 1 && remaining < 1800);
    // A controlled historical cast-level snapshot proves the immutable buff
    // value is carried as well as the real paid clock, without re-derivation.
    retired.party_abilities.warcry(0, 37).unwrap();
    retired.validate().unwrap();
    let journal = Journal::new(&profile(), retired.clone()).unwrap();
    let destination = crate::snapshot_checkpoint(
        &(authority(&self::area(43), true).checkpoint()),
        43,
        camera(),
    );
    let arrival = journal
        .arrive(retired.clone(), destination.clone())
        .unwrap();
    assert_eq!(arrival.party_abilities, retired.party_abilities);
    assert_eq!(arrival.party_abilities.source_level(0), 37);
    assert!(arrival.enmity.is_empty());
    assert_eq!(arrival.inventory, retired.inventory);
    let travelled = journal.travel(retired.clone(), arrival).unwrap();
    assert_eq!(
        travelled
            .active()
            .party_abilities
            .cooldown(Ability::Provoke),
        remaining
    );
    let mut ticked = travelled.active();
    ticked.party_abilities.tick();
    let done = travelled.checkpoint(ticked.clone()).unwrap();
    assert_eq!(
        done.active().party_abilities.cooldown(Ability::Provoke),
        remaining - 1
    );
    // Inactive visits can retain stale paid clocks, without invalid global policy.
    let old_visit = retired.clone();
    let returned = done.arrive(done.active(), old_visit.clone()).unwrap();
    assert_eq!(
        returned.party_abilities.cooldown(Ability::Provoke),
        remaining - 1
    );
    assert_eq!(returned.party_abilities.remaining(0), 1799);
    assert!(returned.enmity.is_empty());
    drop(root);
}
