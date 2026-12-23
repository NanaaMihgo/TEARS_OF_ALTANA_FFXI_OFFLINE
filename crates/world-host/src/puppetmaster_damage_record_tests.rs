//! Independent PDM133/117 compatibility and actual adaptive damage evidence.
//! Private fixtures keep PUP gated and do not establish earned acceptance.
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, PUPPETMASTER_CIRCUITS_SIZE, PUPPETMASTER_DAMAGE_SIZE},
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
    puppetmaster_damage as damage,
    puppetmaster_rewards::Component,
};

static NEXT: AtomicU64 = AtomicU64::new(0);
pub(super) fn temporary(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "ffxi-pdm-{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}
pub(super) fn send(host: &mut Authority, command: Command) -> bool {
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
pub(super) fn capture(host: &Authority, camera: Snapshot) -> Snapshot {
    crate::snapshot_checkpoint(
        &(host.checkpoint()),
        camera.zone,
        crate::saved_camera(&(camera.clone())),
    )
}
pub(super) fn step(host: &mut Authority, ticks: usize) {
    for _ in 0..ticks {
        host.advance(1. / 60.).unwrap();
    }
}
pub(super) fn rehash(bytes: &mut [u8]) {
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
fn old131() -> Snapshot {
    let mut saved = old130();
    assert!(saved.puppetmaster_feedback.adopt());
    saved.validate().unwrap();
    assert_eq!(&saved.encode()[8..12], &131u32.to_le_bytes());
    saved
}
pub(super) fn old132() -> Snapshot {
    let mut saved = old131();
    assert!(saved.puppetmaster_circuits.adopt());
    saved.validate().unwrap();
    assert_eq!(&saved.encode()[8..12], &132u32.to_le_bytes());
    saved
}
fn explicit133(saved: Snapshot) -> Vec<u8> {
    let mut bytes = saved.encode();
    assert_eq!(bytes.len(), PUPPETMASTER_CIRCUITS_SIZE);
    bytes.truncate(bytes.len() - 8);
    bytes.extend(damage::Field::default().encode());
    bytes.extend([0; 8]);
    bytes[8..12].copy_from_slice(&133u32.to_le_bytes());
    rehash(&mut bytes);
    bytes
}
pub(super) fn at_level(mut saved: Snapshot, level: u8, puppetmaster: bool) -> Snapshot {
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
pub(super) fn station_world(zone: u64) -> Authority {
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
    Authority::new_area(
        world_core::collision::CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]),
        glam::Vec2::ZERO,
        zone,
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
    .unwrap()
}
pub(super) fn station(saved: Snapshot) -> Authority {
    let mut host = station_world(saved.zone);
    let area = host.state().area.as_ref().unwrap().clone();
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

pub(super) fn minimal132_without_shared_combat() -> Snapshot {
    // A separate historical profile: no SUP1/COB1/affliction/ATS1/MEL1/SKL1
    // adoption, scroll knowledge or dependent ledgers ever enter this fixture.
    let host = station_world(world_core::campaign::SOUTHERN_SAN_DORIA);
    let mut cp = host.checkpoint();
    cp.career =
        Career::start_campaign_encounters(Job::Warrior, world_core::campaign::Campaign::SanDoria)
            .unwrap();
    cp.inventory = world_core::inventory::Bag::default();
    {
        let portable_data = cp.data_mut();
        portable_data
            .inventory
            .enable_loadout(portable_data.career, portable_data.journey)
    }
    .unwrap();
    let caps = world_core::resources::caps(cp.career);
    cp.health.hp = caps.hp;
    cp.magic.mana = caps.mp;
    cp.puppetmaster_rewards
        .acquire_component(Component::Starter)
        .unwrap();
    cp.puppetmaster_effects.adopt();
    cp.puppetmaster_triggers.adopt();
    cp.puppetmaster_feedback.adopt();
    cp.puppetmaster_circuits.adopt();
    assert!(!cp.tactical.enabled());
    assert!(!cp.tactical.skills.enabled());
    assert!(!cp.tactical.abilities.enabled());
    assert!(!cp.real_magic.support_enabled());
    assert!(!cp.real_magic.control_enabled());
    assert!(!cp.real_magic.additional_enabled());
    assert!(!cp.afflictions.enabled());
    assert!(!cp.party_battle.attributes.enabled());
    assert!(!cp.party_battle.physical.enabled());
    assert!(!cp.weapon_skills.enabled());
    let saved = crate::snapshot_checkpoint(
        &(cp.clone()),
        world_core::campaign::SOUTHERN_SAN_DORIA,
        crate::saved_camera(&(old132())),
    );
    saved
        .validate()
        .expect("minimal historical profile must satisfy the complete dependency graph");
    assert_eq!(&saved.encode()[8..12], &132u32.to_le_bytes());
    saved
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
    deployed_from(
        old132(),
        attachments,
        maneuver,
        low_hp,
        level,
        adopted,
        valoredge,
    )
}
fn deployed_from(
    base: Snapshot,
    attachments: &[u16],
    maneuver: Ability,
    low_hp: bool,
    level: u8,
    adopted: bool,
    valoredge: bool,
) -> Authority {
    let mut saved = at_level(base.clone(), level, true);
    if adopted {
        assert!(saved.puppetmaster_damage.adopt());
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
    saved.puppetmaster_circuits.arrive();
    saved.puppetmaster_damage.arrive();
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
    {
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
    {
        cp.puppetmaster_circuits.scene = cp.pets.player().scene();
        cp.puppetmaster_circuits.population = cp.pets.player().population();
        {
            let portable_data = cp.data_mut();
            portable_data.puppetmaster_circuits.player.bind(
                portable_data.pets.player(),
                portable_data.puppetmaster.assembly(),
                portable_data.puppetmaster.player.attachment_clock,
            )
        };
    }
    if adopted {
        {
            let portable_data = cp.data_mut();
            portable_data.puppetmaster_damage.player.bind(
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
        crate::snapshot_checkpoint(&(host.checkpoint()), 42, crate::saved_camera(&(old132())));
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
fn puppetmaster_damage_quiet_explicit_adoption_requires_pct_and_changes_only_pdm_policy() {
    let mut host = station(old131());
    let before = host.checkpoint();
    assert!(host.state().puppetmaster_damage_blocker().is_some());
    assert!(!send(&mut host, Command::AdoptPuppetmasterDamage));
    assert_eq!(host.checkpoint(), before.clone());
    assert!(send(&mut host, Command::AdoptPuppetmasterCircuits));
    assert!(!host.state().puppetmaster_damage.adopted());
    let mut old = capture(&host, old132());
    old.health.hp -= 1;
    if old.magic.mana > 0 {
        old.magic.mana -= 1;
    }
    host = station(old.clone());
    let before = capture(&host, old.clone());
    assert_eq!(host.state().puppetmaster_damage_blocker(), None);
    assert!(send(&mut host, Command::AdoptPuppetmasterDamage));
    let adopted = capture(&host, before.clone());
    let mut expected = before.clone();
    assert!(expected.puppetmaster_damage.adopt());
    assert_eq!(
        adopted.clone(),
        expected.clone(),
        "quiet policy adoption cannot pay, refill, advance or reseed"
    );
    let previous = before.encode();
    let bytes = adopted.encode();
    assert_eq!(&bytes[8..12], &133u32.to_le_bytes());
    assert_eq!(bytes.len(), PUPPETMASTER_DAMAGE_SIZE);
    assert_eq!(
        &bytes[12..PUPPETMASTER_CIRCUITS_SIZE - 8],
        &previous[12..PUPPETMASTER_CIRCUITS_SIZE - 8]
    );
    assert!(std::panic::catch_unwind(|| adopted.encode_extended(132)).is_err());
    let before = host.checkpoint();
    assert!(!send(&mut host, Command::AdoptPuppetmasterDamage));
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
fn puppetmaster_damage_fresh_paid_starter_adopts_all_policies_only_after_actual_payment() {
    let mut saved = at_level(old132(), 30, false);
    saved.puppetmaster_rewards = Default::default();
    saved.puppetmaster_effects = Default::default();
    saved.puppetmaster_triggers = Default::default();
    saved.puppetmaster_feedback = Default::default();
    saved.puppetmaster_circuits = Default::default();
    saved.puppetmaster_damage = Default::default();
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
    assert!(!host.state().puppetmaster_damage.adopted());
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
    assert!(paid.puppetmaster_circuits.adopted());
    assert!(paid.puppetmaster_damage.adopted());
    assert!(paid.puppetmaster_rewards.starter_earned());
    assert_eq!(paid.wallet.gil(), 9000);
    assert_eq!(paid.inventory.count(Item::decode(17859).unwrap()), 1);
    assert_eq!(paid.health, funded.health);
    assert_eq!(paid.magic, funded.magic);
    assert_eq!(paid.career, funded.career);
    assert_eq!(paid.pets, funded.pets);
    assert_eq!(&paid.encode()[8..12], &134u32.to_le_bytes());
    assert!(paid.puppetmaster_toolkit.adopted());
    let before = host.checkpoint();
    assert!(!send(
        &mut host,
        Command::AcquirePuppetmasterComponent(Component::Starter)
    ));
    assert_eq!(host.checkpoint(), before.clone());
}

#[test]
fn puppetmaster_damage_all_visited_journal117_adoption_backup_cas_retry_and_second_continue_are_atomic(
) {
    let host = station(old132());
    let home = capture(&host, old132());
    let home_area = host.state().area.as_ref().unwrap().as_ref().clone();
    let mut destination = home.clone();
    destination.zone = 42;
    let field_host = crate::beastmaster_record_tests::source_authority(destination.clone(), true);
    let field_area = field_host.state().area.as_ref().unwrap().as_ref().clone();
    let destination = capture(&field_host, destination.clone());
    let areas = [home_area.clone(), field_area];
    let profile = Profile::new("PdmVisits".into()).unwrap();
    let first = Journal::new(&profile, home.clone()).unwrap();
    let arrived = first.arrive(home.clone(), destination.clone()).unwrap();
    let away = first.travel(home.clone(), arrived.clone()).unwrap();
    let returned = away.arrive(arrived.clone(), home.clone()).unwrap();
    let journal = away
        .travel(arrived, returned.clone())
        .unwrap()
        .first_commit();
    assert_eq!(journal.world_count(), 2);
    let root = temporary("journal117");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let original = fs::read(store.path()).unwrap();
    assert_eq!(&original[8..12], &116u32.to_le_bytes());
    assert!(journal
        .adopt_puppetmaster_damage_from(returned.clone(), std::slice::from_ref(&home_area))
        .is_err());
    assert!(journal
        .adopt_puppetmaster_damage_from(returned.clone(), &[home_area.clone(), home_area])
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), original);
    let candidate = journal
        .adopt_puppetmaster_damage_from(returned.clone(), &areas)
        .unwrap()
        .unwrap();
    let competing = journal.checkpoint(returned).unwrap();
    store.commit(Some(journal.revision()), &competing).unwrap();
    let latest_original = fs::read(store.path()).unwrap();
    assert!(store.commit(Some(journal.revision()), &candidate).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), latest_original);
    assert!(store
        .adopt_puppetmaster_damage(journal.revision(), &areas)
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), latest_original);
    let current = store.load().unwrap().unwrap();
    assert!(store
        .adopt_puppetmaster_damage(current.revision(), &areas)
        .unwrap());
    let upgraded_bytes = fs::read(store.path()).unwrap();
    assert_eq!(&upgraded_bytes[8..12], &117u32.to_le_bytes());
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
        assert!(expected.puppetmaster_damage.adopt());
        assert_eq!(
            after, expected,
            "adoption may change only the explicit policy flag"
        );
    }
    assert!(!store
        .adopt_puppetmaster_damage(upgraded.revision(), &areas)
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
    assert!(next_world.puppetmaster_damage.adopted());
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

pub(super) fn native_field(saved: Snapshot) -> Authority {
    use world_core::{
        area::{Actor, Binding, Definition, Role},
        collision::CollisionWorld,
    };
    let field = true;
    let scene = if field {
        42
    } else {
        world_core::campaign::SOUTHERN_SAN_DORIA
    };
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: if field { 206 } else { 230 },
                entity_slot: if field { 6820 } else { 6950 },
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: if field {
                    world_core::nation_mission::finale::COMMANDERS[0]
                } else {
                    world_core::beastmaster_gear::SUPPLIER
                },
                source_row: 128,
                name: if field {
                    "Rojgnoj".into()
                } else {
                    "Valeriano".into()
                },
                home: if field {
                    glam::Vec3::new(1.7, 0., 0.)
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

fn arrive_fields(saved: &mut Snapshot) {
    saved.pets.arrive();
    saved.puppetmaster.arrive();
    saved.puppetmaster_effects.arrive();
    saved.puppetmaster_triggers.arrive();
    saved.puppetmaster_feedback.arrive();
    saved.puppetmaster_circuits.arrive();
    saved.puppetmaster_damage.arrive();
}
fn native_deployed() -> Authority {
    let mut saved = at_level(old132(), 75, true);
    assert!(saved.puppetmaster_damage.adopt());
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
    for (slot, id) in [2414, 2255, 2238, 2353].into_iter().enumerate() {
        saved.puppetmaster_rewards.learn_attachment(id).unwrap();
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
    for _ in 0..150 {
        saved.puppetmaster.award_skill(0, 75);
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
    for maneuver in [
        Ability::WaterManeuver,
        Ability::ThunderManeuver,
        Ability::FireManeuver,
    ] {
        assert!(send(&mut host, Command::UsePuppetmasterAbility(maneuver)));
        step(&mut host, 600);
    }
    saved = capture(&host, saved.clone());
    arrive_fields(&mut saved);
    saved.zone = 42;
    host = native_field(saved.clone());
    let mut cp = host.checkpoint();
    let enemy = world_core::nation_mission::finale::COMMANDERS[0];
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
    cp.puppetmaster_feedback.scene = 42;
    cp.puppetmaster_feedback.population = cp.area_identity;
    {
        let portable_data = cp.data_mut();
        portable_data.puppetmaster_feedback.player.bind(
            portable_data.pets.player(),
            portable_data.puppetmaster.assembly(),
        )
    };
    cp.puppetmaster_circuits.scene = 42;
    cp.puppetmaster_circuits.population = cp.area_identity;
    {
        let portable_data = cp.data_mut();
        portable_data.puppetmaster_circuits.player.bind(
            portable_data.pets.player(),
            portable_data.puppetmaster.assembly(),
            portable_data.puppetmaster.player.attachment_clock,
        )
    };
    {
        let portable_data = cp.data_mut();
        portable_data.puppetmaster_damage.player.bind(
            portable_data.pets.player(),
            portable_data.puppetmaster.assembly(),
        )
    };
    host.restore(cp.clone()).unwrap();
    assert!(send(&mut host, Command::SelectTarget(Some(enemy))));
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Deploy)
    ));
    host
}
fn native_pending() -> (Authority, Snapshot) {
    let mut host = native_deployed();
    for _ in 0..1600 {
        step(&mut host, 1);
        if host.state().puppetmaster_damage.player.steam.is_some()
            && host.state().puppetmaster_damage.player.volt_rng != 0
            && host
                .state()
                .pets
                .player()
                .pending()
                .is_some_and(|q| q.action == 400)
        {
            let mut camera = old132();
            camera.zone = 42;
            let saved = capture(&host, camera.clone());
            saved.validate().unwrap();
            return (host, saved.clone());
        }
    }
    panic!("actual native packets and paid melee never produced nonempty Steam/Volt state with a live pending channel");
}
fn converter_pending(adopted: bool) -> (Authority, Snapshot) {
    let mut host = deployed(&[2267], Ability::DarkManeuver, false, adopted);
    let mut cp = host.checkpoint();
    let mp = cp.pets.player().mp();
    assert!(cp.pets.player_mut().spend_mp(mp));
    host.restore(cp.clone()).unwrap();
    let saved = wait_pending(&mut host, 464);
    (host, saved.clone())
}

#[test]
fn puppetmaster_damage_nonempty132_quotes_pulses_accuracy_rng_and_zero133_are_lossless_twice() {
    let mut caster = deployed(&[2268], Ability::LightManeuver, true, false);
    let quote = wait_pending(&mut caster, 420);
    assert!(
        quote
            .puppetmaster_circuits
            .player
            .pending
            .unwrap()
            .conserver
    );
    let (mut converter, paid) = converter_pending(false);
    step(
        &mut converter,
        usize::from(paid.pets.player().pending().unwrap().remaining),
    );
    assert!(send(
        &mut converter,
        Command::UsePuppetmasterAbility(Ability::Retrieve)
    ));
    let pulse = capture(&converter, paid);
    assert!(pulse.puppetmaster_circuits.player.pulse.is_some());
    let mut flashed = deployed_from(
        minimal132_without_shared_combat(),
        &[2263],
        Ability::LightManeuver,
        false,
        1,
        false,
        false,
    );
    let channel = wait_pending(&mut flashed, 461);
    step(
        &mut flashed,
        usize::from(channel.pets.player().pending().unwrap().remaining),
    );
    assert!(send(
        &mut flashed,
        Command::UsePuppetmasterAbility(Ability::Deactivate)
    ));
    let mut cp = flashed.checkpoint();
    let enemy = 0x01064007;
    cp.position = cp.area_motion.pose(enemy).unwrap().position - glam::Vec3::X * 2.;
    assert!(!cp.tactical.enabled());
    assert!(!cp.tactical.skills.enabled());
    assert!(!cp.tactical.abilities.enabled());
    assert!(!cp.real_magic.support_enabled());
    assert!(!cp.real_magic.control_enabled());
    assert!(!cp.real_magic.additional_enabled());
    assert!(!cp.afflictions.enabled());
    assert!(!cp.party_battle.physical.enabled());
    let compatible = crate::snapshot_checkpoint(
        &(cp.clone()),
        channel.zone,
        crate::saved_camera(&(channel.clone())),
    );
    compatible
        .validate()
        .expect("the old132 zero-SKL fixture must satisfy every saved dependency before restore");
    flashed.restore(cp.clone()).unwrap();
    for _ in 0..240 {
        if flashed.state().puppetmaster_circuits.accuracy_rng() != 0 {
            break;
        }
        step(&mut flashed, 1);
    }
    assert_ne!(
        flashed.state().puppetmaster_circuits.accuracy_rng(),
        0,
        "an actual native impact must consume PCT accuracy RNG"
    );
    let accuracy = capture(&flashed, channel.clone());
    for (index, old) in [quote.clone(), pulse, accuracy.clone()]
        .into_iter()
        .enumerate()
    {
        old.validate().unwrap();
        assert!(!old.puppetmaster_damage.used());
        let original = old.encode();
        assert_eq!(&original[8..12], &132u32.to_le_bytes());
        let extended = explicit133(old.clone());
        assert_eq!(extended.len(), PUPPETMASTER_DAMAGE_SIZE);
        assert_eq!(
            &extended[12..PUPPETMASTER_CIRCUITS_SIZE - 8],
            &original[12..original.len() - 8]
        );
        assert_eq!(Snapshot::decode(&extended).unwrap(), old);
        assert_eq!(Snapshot::decode(&extended).unwrap().encode(), original);
        let root = temporary(&format!("old132-{index}"));
        let store = SaveStore::new(&root, old.zone);
        store.write(old).unwrap();
        let first = store.read().unwrap();
        store.write(first).unwrap();
        let second = store.read().unwrap();
        assert_eq!(second.encode(), original);
        assert!(!second.puppetmaster_damage.adopted());
        fs::remove_dir_all(root).unwrap();
    }
    let mut resumed = crate::beastmaster_record_tests::source_authority(quote.clone(), true);
    step(
        &mut caster,
        usize::from(quote.pets.player().pending().unwrap().remaining),
    );
    step(
        &mut resumed,
        usize::from(quote.pets.player().pending().unwrap().remaining),
    );
    assert_eq!(caster.checkpoint(), resumed.checkpoint());
}

#[test]
fn puppetmaster_damage_actual_native_history_and_pending_volt_contact_continue_twice_without_reroll(
) {
    let (mut host, paid) = native_pending();
    assert_eq!(
        paid.puppetmaster_damage.player.steam.unwrap().family,
        damage::SteamFamily::Blunt
    );
    let rng = paid.puppetmaster_damage.player.volt_rng;
    assert_ne!(rng, 0);
    let root = temporary("native-paid");
    let store = SaveStore::new(&root, 42);
    store.write(paid.clone()).unwrap();
    let first = store.read().unwrap();
    store.write(first).unwrap();
    let second = store.read().unwrap();
    assert_eq!(second, paid);
    let mut resumed = native_field(second);
    assert_eq!(resumed.state().puppetmaster_damage.player.volt_rng, rng);
    let ticks = usize::from(paid.pets.player().pending().unwrap().remaining);
    step(&mut host, ticks);
    step(&mut resumed, ticks);
    assert_eq!(host.checkpoint(), resumed.checkpoint());
    let after = capture(&resumed, paid);
    store.write(after.clone()).unwrap();
    let mut third = native_field(store.read().unwrap());
    step(&mut resumed, 180);
    step(&mut third, 180);
    assert_eq!(resumed.checkpoint(), third.checkpoint());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_damage_canonical_memory_rng_tail_and_lossy_downgrade_reject_without_repair() {
    let (_, saved) = native_pending();
    let original = saved.encode();
    assert_eq!(&original[8..12], &133u32.to_le_bytes());
    for at in [
        PUPPETMASTER_CIRCUITS_SIZE - 8 + 4,
        PUPPETMASTER_CIRCUITS_SIZE - 8 + 64 + 44,
        PUPPETMASTER_CIRCUITS_SIZE - 8 + 576,
        PUPPETMASTER_DAMAGE_SIZE - 9,
    ] {
        let mut bytes = original.clone();
        bytes[at] ^= 1;
        rehash(&mut bytes);
        assert!(Snapshot::decode(&bytes).is_err());
    }
    for count in [0, 4, 255] {
        let mut bytes = original.clone();
        bytes[PUPPETMASTER_CIRCUITS_SIZE - 8 + 64 + 43] = count;
        rehash(&mut bytes);
        assert!(Snapshot::decode(&bytes).is_err());
    }
    let mut bytes = original.clone();
    bytes[8..12].copy_from_slice(&132u32.to_le_bytes());
    rehash(&mut bytes);
    assert!(Snapshot::decode(&bytes).is_err());
    assert!(std::panic::catch_unwind(|| saved.encode_extended(132)).is_err());
    assert!(Snapshot::decode(&original[..original.len() - 1]).is_err());
    let root = temporary("forged");
    let store = SaveStore::new(&root, 42);
    store.write(saved).unwrap();
    let mut forged = original;
    forged[PUPPETMASTER_CIRCUITS_SIZE - 8 + 64 + 43] = 4;
    rehash(&mut forged);
    fs::write(&store.path, &forged).unwrap();
    assert!(store.read().is_err());
    assert_eq!(fs::read(&store.path).unwrap(), forged);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_damage_real_retreat_travel_clears_steam_preserves_volt_rng_and_continues_twice() {
    let (mut host, paid) = native_pending();
    // The fight ends at the home range, which this small floor holds.
    host.set_chase_range(0.);
    let rng = paid.puppetmaster_damage.player.volt_rng;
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
    for _ in 0..600 {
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
    let owner = world_core::nation_mission::finale::COMMANDERS[0];
    assert!(host.state().area_combat.remaining(owner).unwrap() > 0);
    let live = host.checkpoint();
    let outgoing = host.pet_departure_checkpoint().unwrap();
    assert_eq!(host.checkpoint(), live.clone());
    assert!(outgoing.puppetmaster_damage.player.steam.is_none());
    assert_eq!(outgoing.puppetmaster_damage.player.volt_rng, rng);
    host.preflight_restore(outgoing.clone()).unwrap();
    let outgoing =
        crate::snapshot_checkpoint(&(outgoing.clone()), 42, crate::saved_camera(&(paid)));
    outgoing.validate().unwrap();
    let mut destination = outgoing.clone();
    arrive_fields(&mut destination);
    destination.zone = world_core::campaign::SOUTHERN_SAN_DORIA;
    let home = station(destination.clone());
    let destination = capture(&home, destination.clone());
    let profile = Profile::new("PdmTravel".into()).unwrap();
    let first = Journal::new(&profile, outgoing.clone()).unwrap();
    let arrived = first.arrive(outgoing.clone(), destination.clone()).unwrap();
    assert!(arrived.puppetmaster_damage.player.steam.is_none());
    assert_eq!(arrived.puppetmaster_damage.player.volt_rng, rng);
    assert_eq!(arrived.pets.player().hp(), outgoing.pets.player().hp());
    assert_eq!(arrived.pets.player().mp(), outgoing.pets.player().mp());
    let root = temporary("travel");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &first).unwrap();
    let traveled = first.travel(outgoing.clone(), arrived.clone()).unwrap();
    store.commit(Some(first.revision()), &traveled).unwrap();
    let loaded = store.load().unwrap().unwrap();
    assert_eq!(loaded.active(), arrived);
    let mut resumed = station(loaded.active());
    assert_eq!(resumed.state().puppetmaster_damage.player.volt_rng, rng);
    step(&mut resumed, 90);
    let phase = capture(&resumed, arrived);
    let next = loaded.checkpoint(phase.clone()).unwrap();
    store.commit(Some(loaded.revision()), &next).unwrap();
    let mut second = station(store.load().unwrap().unwrap().active());
    step(&mut resumed, 90);
    step(&mut second, 90);
    assert_eq!(resumed.checkpoint(), second.checkpoint());
    assert_eq!(second.state().puppetmaster_damage.player.volt_rng, rng);
    assert!(second.state().puppetmaster_damage.player.steam.is_none());
    fs::remove_dir_all(root).unwrap();
}
