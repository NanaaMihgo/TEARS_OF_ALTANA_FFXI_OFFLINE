//! PGE140/124 host evidence. Quest victories, eligibility and initial finite
//! resources are explicit domain fixtures; reward reports/payments, equipment,
//! maneuvers and rest use actual commands. No native quest/road walk is claimed.
use super::puppetmaster_damage_record_tests::{capture, old132, rehash, send, step, temporary};
use super::puppetmaster_trial_source_record_tests::{initial, old134, station_world_source};
use crate::{
    identity::{CharacterEntry, Profile},
    journal::{Journal, Store},
    save::{
        self, SaveStore, Snapshot, PUPPETMASTER_AUXILIARY_SIZE, PUPPETMASTER_GEAR_EFFECTS_SIZE,
    },
    Host,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    artifact_chains::Piece,
    authority::{Authority, Command, Request},
    inventory::Item,
    jobs::Job,
    loadout::Slot,
    puppetmaster::{Ability, Frame, Head},
    puppetmaster_gear_effects as pge,
    puppetmaster_rewards::Component,
};
fn root(label: &str) -> PathBuf {
    temporary(&format!(
        "pge-{label}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}
pub(super) fn station() -> Authority {
    // Bounded analytical population/floor with exact native source identities;
    // both sources are within ordinary2.5m/LOS, not a native town route claim.
    let scene = world_core::campaign::SOUTHERN_SAN_DORIA;
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: 230,
                entity_slot: 6950,
                entity_source: 91,
                area_source: 92,
            },
            vec![
                Actor {
                    id: world_core::puppetmaster_gear::STATION,
                    source_row: 97,
                    name: "Endracion".into(),
                    home: glam::Vec3::new(0., 0., 2.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                },
                Actor {
                    id: world_core::puppetmaster_gear::SUPPLIER,
                    source_row: 128,
                    name: "Valeriano".into(),
                    home: glam::Vec3::new(2., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                },
            ],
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
        scene,
        area,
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
    .with_party_ability_content(true)
    .unwrap()
    .with_puppetmaster_trial_source_content(true)
    .unwrap()
    .with_puppetmaster_trial_runtime_content(true)
    .unwrap()
    .with_puppetmaster_gear_effects_content(true)
    .unwrap()
}
pub(super) fn restore(mut host: Authority, saved: Snapshot) -> Authority {
    let area = host.state().area.as_ref().unwrap().clone();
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
        cp.position = area.spawn().unwrap();
    }
    host.restore(cp.clone()).unwrap();
    host
}
fn backups(path: &Path) -> usize {
    fs::read_dir(path)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|v| v == "bak"))
        .count()
}
fn adopt(host: &mut Host) -> Result<bool, String> {
    let bytes = Request {
        sequence: host.next_sequence(),
        command: Command::AdoptPuppetmasterGearEffects,
    }
    .encode()
    .unwrap();
    assert_eq!(bytes.len(), 32);
    assert_eq!(bytes[9], 197);
    assert_eq!(&bytes[20..32], &[0; 12]);
    host.receive(&bytes)
}
fn load(path: &Path, areas: Vec<Definition>) -> (CharacterEntry, Host) {
    let mut entry = CharacterEntry::load(path);
    let mut host = Host::with_connections(
        station(),
        entry.gate(),
        SaveStore::new(path, world_core::campaign::SOUTHERN_SAN_DORIA),
        Arc::new(crate::connections::puppetmaster_auxiliary_test_graph(areas)),
    );
    host.continue_character(&mut entry).unwrap();
    (entry, host)
}
#[test]
fn puppetmaster_gear_effects_save140_complete139_prefix_zero_fallback_and_context() {
    let mut old = initial(old134(), false);
    old.puppetmaster_auxiliary.adopt();
    let before = old.encode();
    assert_eq!(&before[8..12], &139u32.to_le_bytes());
    let mut saved = old.clone();
    assert!(saved.puppetmaster_gear_effects.adopt());
    let bytes = saved.encode();
    assert_eq!(bytes.len(), PUPPETMASTER_GEAR_EFFECTS_SIZE);
    assert_eq!(&bytes[8..12], &140u32.to_le_bytes());
    assert_eq!(
        &bytes[12..PUPPETMASTER_AUXILIARY_SIZE - 8],
        &before[12..before.len() - 8]
    );
    assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
    assert!(std::panic::catch_unwind(|| saved.encode_extended(139)).is_err());
    let mut empty = before[..before.len() - 8].to_vec();
    empty.extend([0; pge::RECORD_SIZE]);
    empty.extend([0; 8]);
    empty[8..12].copy_from_slice(&140u32.to_le_bytes());
    rehash(&mut empty);
    assert_eq!(Snapshot::decode(&empty).unwrap().encode(), before);
    let at = PUPPETMASTER_AUXILIARY_SIZE - 8;
    for offset in [0, 4, 6, 8, 16, 17, 19, 28, 51, 127] {
        let mut bad = bytes.clone();
        bad[at + offset] ^= 0x40;
        rehash(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "PGE byte{offset}");
    }
    let mut no_pet = saved.clone();
    no_pet.puppetmaster_gear_effects.rest_tick(1, true);
    assert!(no_pet.validate().is_err());
    let mut no_toolkit = saved.clone();
    no_toolkit.puppetmaster_toolkit = Default::default();
    assert!(no_toolkit.validate().is_err());
    let mut tail = bytes;
    tail.push(0);
    assert!(Snapshot::decode(&tail).is_err());
    let mut independent = initial(old134(), false);
    let original = independent.encode();
    independent.puppetmaster_gear_effects.adopt();
    assert!(!independent.puppetmaster_auxiliary.used());
    assert!(!independent.puppetmaster_stringing.used());
    assert_eq!(&independent.encode()[8..12], &140u32.to_le_bytes());
    independent.puppetmaster_gear_effects = Default::default();
    assert_eq!(independent.encode(), original);
}
#[test]
fn puppetmaster_gear_effects_actual197_all_visited_backup_cas_no_grants_or_psr_dependency() {
    let path = root("adoption");
    let mut entry = CharacterEntry::load(&path);
    entry.create("GearVisits".into()).unwrap();
    let profile = entry.view().profile.as_ref().unwrap().clone();
    let mut old = old132();
    old.puppetmaster_damage.adopt();
    old.zone = 42;
    let old_host = super::beastmaster_record_tests::source_authority(old.clone(), true);
    old = capture(&old_host, old.clone());
    let field_area = old_host.state().area.as_ref().unwrap().as_ref().clone();
    let station_area = station().state().area.as_ref().unwrap().as_ref().clone();
    let active = capture(
        &restore(station(), initial(old134(), false)),
        initial(old134(), false),
    );
    assert_ne!(active.career.main(), Some(Job::Puppetmaster));
    let first = Journal::new(&profile, old.clone()).unwrap();
    let arrival = first.arrive(old.clone(), active.clone()).unwrap();
    let first = first.travel(old.clone(), arrival).unwrap();
    let original = first.checkpoint(active.clone()).unwrap().first_commit();
    let history = original.visited_worlds().collect::<Vec<_>>();
    let store = Store::new(&path, &profile).unwrap();
    store.commit(None, &original).unwrap();
    let bytes = fs::read(store.path()).unwrap();
    // An explicit empty124 can carry complete139 records without adopting PWA
    // or PSR. Each inner record canonicalizes back to its exact old format.
    let mut empty124 = bytes[..48].to_vec();
    empty124[8..12].copy_from_slice(&124u32.to_le_bytes());
    for before in &history {
        empty124.extend(before.encode_extended(140));
    }
    empty124.extend(b"PIS1");
    empty124.extend(1u32.to_le_bytes());
    empty124.extend([0; 8]);
    empty124.extend([0; 8]);
    rehash(&mut empty124);
    fs::write(store.path(), &empty124).unwrap();
    let empty = store.load().unwrap().unwrap();
    assert_eq!(empty.active(), active.clone());
    for (before, after) in history.iter().zip(empty.visited_worlds()) {
        assert_eq!(before.encode(), after.encode());
        assert!(!after.puppetmaster_gear_effects.used());
        assert!(!after.puppetmaster_stringing.used());
    }
    fs::write(store.path(), &bytes).unwrap();
    let mut changed_binding = field_area.binding();
    changed_binding.area_source ^= 1;
    let changed = Definition::new_with_spawn(
        changed_binding,
        field_area.actors().to_vec(),
        field_area.spawn().unwrap(),
    )
    .unwrap();
    for areas in [
        vec![station_area.clone()],
        vec![station_area.clone(), changed],
        vec![station_area.clone(), field_area.clone(), field_area.clone()],
    ] {
        let (_entry, mut host) = load(&path, areas);
        let before = Box::new(host.checkpoint());
        assert!(adopt(&mut host).is_err());
        assert!(host.checkpoint() == *before);
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        assert_eq!(backups(&path), 0);
    }
    let areas = vec![station_area, field_area];
    let (_entry, mut stale) = load(&path, areas.clone());
    let before = Box::new(stale.checkpoint());
    let competing = original.checkpoint(active.clone()).unwrap();
    store.commit(Some(original.revision()), &competing).unwrap();
    let latest = fs::read(store.path()).unwrap();
    assert!(adopt(&mut stale).is_err());
    assert!(stale.checkpoint() == *before);
    assert_eq!(fs::read(store.path()).unwrap(), latest);
    assert_eq!(backups(&path), 0);
    let (_entry, mut host) = load(&path, areas.clone());
    let mut expected = Box::new(host.checkpoint());
    expected.puppetmaster_gear_effects.adopt();
    assert!(adopt(&mut host).unwrap());
    assert!(host.checkpoint() == *expected);
    let upgraded = store.load().unwrap().unwrap();
    let upgraded_bytes = fs::read(store.path()).unwrap();
    assert_eq!(&upgraded_bytes[8..12], &124u32.to_le_bytes());
    let trailer = 48 + 2 * PUPPETMASTER_GEAR_EFFECTS_SIZE;
    assert_eq!(&upgraded_bytes[trailer..trailer + 4], b"PIS1");
    assert_eq!(&upgraded_bytes[trailer + 8..trailer + 16], &[0; 8]);
    for offset in [0, 4, 8, 12] {
        let mut bad = upgraded_bytes.clone();
        bad[trailer + offset] ^= 0x40;
        rehash(&mut bad);
        fs::write(store.path(), bad).unwrap();
        assert!(store.load().is_err(), "journal124 trailer {offset}");
    }
    fs::write(store.path(), &upgraded_bytes).unwrap();
    for (before, after) in history.into_iter().zip(upgraded.visited_worlds()) {
        let mut expected = before.clone();
        if expected.puppetmaster_toolkit.adopted() && expected.puppetmaster_rewards.starter_earned()
        {
            expected.puppetmaster_gear_effects.adopt();
        }
        assert_eq!(after, expected.clone());
        assert!(!after.puppetmaster_stringing.used());
    }
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        competing.revision(),
        save::fingerprint(&latest)
    ));
    assert_eq!(fs::read(backup).unwrap(), latest);
    assert_eq!(backups(&path), 1);
    assert!(!adopt(&mut host).unwrap());
    assert_eq!(fs::read(store.path()).unwrap(), upgraded_bytes);
    let (_entry, cold) = load(&path, areas);
    assert!(cold.checkpoint() == host.checkpoint());
    let mut absent_entry = CharacterEntry::load(&path);
    let mut absent = Host::new(
        station_world_source()
            .with_puppetmaster_trial_runtime_content(true)
            .unwrap(),
        absent_entry.gate(),
        SaveStore::new(&path, active.zone),
    );
    assert!(absent.continue_character(&mut absent_entry).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), upgraded_bytes);
    fs::remove_dir_all(path).unwrap();
}

fn funded_source() -> (Box<Authority>, Snapshot) {
    let mut saved = super::puppetmaster_master_actions_record_tests::eligible134();
    assert_eq!(world_core::melee_skills::career_level(saved.career), 75);
    // Explicit finite starting balance and owned head eligibility; these are
    // fixtures, not ordinary gil farming or a new assembly acquisition proof.
    let mut wallet = saved.wallet.prepare().encode();
    wallet[16..20].copy_from_slice(&100_000u32.to_le_bytes());
    saved.wallet = world_core::currency::Wallet::decode(&wallet).unwrap();
    saved
        .puppetmaster_rewards
        .acquire_component(Component::ValoredgeKit)
        .unwrap();
    if saved.inventory.count(Item::Animator) == 0 {
        assert!(saved.inventory.add(Item::Animator, 1));
    }
    if saved.inventory.equipped(Slot::Range) != Some(Item::Animator) {
        assert!({
            let portable_data = saved.data_mut();
            portable_data.inventory.equip_slot(
                Slot::Range,
                Some(Item::Animator),
                portable_data.career,
            )
        });
    }
    assert_eq!(saved.inventory.equipped(Slot::Range), Some(Item::Animator));
    saved.health.hp = saved.resource_caps().hp - 19;
    let host = restore(station(), saved.clone());
    // The reused eligibility fixture has diagnostic scene42. Capture the
    // actual loaded station scene before admitting any PET, so later placed
    // PET checkpoints retain their real scene/population binding on disk.
    let mut camera = saved.clone();
    camera.zone = host.state().area.as_ref().unwrap().binding().scene;
    let saved = capture(&host, camera.clone());
    (Box::new(host), saved.clone())
}
fn earn_reports_and_commissions(host: &mut Authority) {
    for piece in [Piece::Weapon, Piece::Legs, Piece::Head] {
        assert!(send(host, Command::ClaimPuppetmasterArtifact(piece)));
        assert_eq!(host.state().puppetmaster_rewards.quest_stage(piece), 1);
        step(host, 1);
        // Seed only accepted post-victory eligibility through the existing
        // producer. Actual wire183 report below must mint the earned inventory.
        // This does not claim native quest combat or route completion.
        let mut cp = host.checkpoint();
        let row = world_core::puppetmaster_gear::step(piece);
        assert!({
            let portable_data = cp.data_mut();
            portable_data.puppetmaster_rewards.record_victory(
                row.area,
                row.actor,
                portable_data.clock.ticks(),
            )
        }
        .unwrap());
        host.restore(cp.clone()).unwrap();
        assert!(send(host, Command::ClaimPuppetmasterArtifact(piece)));
        assert_eq!(host.state().inventory.count(row.item), 1);
        assert_eq!(host.state().puppetmaster_rewards.quest_stage(piece), 3);
        assert!(!send(host, Command::ClaimPuppetmasterArtifact(piece)));
    }
    let start = host.state().wallet.gil();
    for piece in [Piece::Body, Piece::Hands, Piece::Feet] {
        let row = world_core::puppetmaster_gear::step(piece);
        let gil = host.state().wallet.gil();
        assert!(send(host, Command::ClaimPuppetmasterArtifact(piece)));
        assert_eq!(host.state().wallet.gil(), gil - row.price);
        assert_eq!(host.state().inventory.count(row.item), 1);
        assert!(!send(host, Command::ClaimPuppetmasterArtifact(piece)));
        assert_eq!(host.state().wallet.gil(), gil - row.price);
    }
    assert_eq!(host.state().wallet.gil(), start - 48_000);
    let before = host.state().wallet.gil();
    assert!(send(
        host,
        Command::BuyPuppetmasterSupply(Item::AnimatorPlusOne)
    ));
    assert_eq!(host.state().wallet.gil(), before - 40_000);
    assert_eq!(host.state().inventory.count(Item::AnimatorPlusOne), 1);
    assert!(!send(
        host,
        Command::BuyPuppetmasterSupply(Item::AnimatorPlusOne)
    ));
    assert_eq!(host.state().wallet.gil(), before - 40_000);
}
fn equip(host: &mut Authority, slot: Slot, item: Option<Item>) {
    assert!(send(host, Command::EquipSlot { slot, item }));
    assert_eq!(host.state().inventory.equipped(slot), item);
}
#[test]
fn puppetmaster_gear_effects_actual_earned_inventory_paid88k_equip_caps_and_two_rest_continues() {
    let path = root("earned-rest");
    let (mut host, model) = funded_source();
    let before = Box::new(host.checkpoint());
    assert!(send(&mut host, Command::AdoptPuppetmasterGearEffects));
    assert_eq!(host.state().health, before.health);
    assert_eq!(host.state().magic, before.magic);
    assert_eq!(host.state().inventory, before.inventory);
    assert_eq!(host.state().wallet, before.wallet);
    earn_reports_and_commissions(&mut host);
    assert_eq!(host.state().wallet.gil(), 12_000);
    let baseline = world_core::physical::player(host.state());
    let base_caps = host.state().resource_caps();
    let hp = host.state().health.hp;
    for piece in [
        Piece::Head,
        Piece::Body,
        Piece::Hands,
        Piece::Legs,
        Piece::Feet,
    ] {
        let row = world_core::puppetmaster_gear::step(piece);
        equip(&mut host, row.slot, Some(row.item));
        assert_eq!(
            host.state().health.hp,
            hp,
            "equip raises ceiling without healing"
        );
    }
    let turbo = Item::TurboAnimator;
    equip(&mut host, Slot::Range, Some(turbo));
    assert_eq!(
        world_core::physical::player(host.state()).stats.0[1],
        baseline.stats.0[1] + 5
    );
    equip(&mut host, Slot::Range, Some(Item::AnimatorPlusOne));
    assert_eq!(host.state().resource_caps().hp, base_caps.hp + 55);
    let all = world_core::physical::player(host.state());
    for (index, bonus) in [(0, 3), (1, 7), (3, 3), (5, 3), (6, 3)] {
        assert_eq!(all.stats.0[index], baseline.stats.0[index] + bonus);
    }
    assert!(all.accuracy >= baseline.accuracy + 5);
    assert_eq!(host.state().health.hp, hp);
    assert!(!host.state().puppetmaster_auxiliary.used());
    assert!(!host.state().puppetmaster_stringing.used());
    assert!(send(
        &mut host,
        Command::ConfigurePuppetmaster {
            head: Head::Valoredge,
            frame: Frame::Harlequin
        }
    ));
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    let cap = pge::pet_caps(
        host.state().puppetmaster_gear_effects,
        host.state().career,
        host.state().inventory,
        host.state().puppetmaster,
        75,
        true,
    );
    assert_eq!(host.state().pets.player().hp(), cap.hp);
    assert_eq!(host.state().pets.player().mp(), cap.mp);
    step(&mut host, 1);
    assert!(host.state().pets.player().placed());
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::WindManeuver)
    ));
    let captures = host.state().puppetmaster_gear_effects.captures();
    assert_eq!(captures.iter().filter(|c| c.bonus == 1).count(), 1);
    equip(&mut host, Slot::Hands, None);
    assert_eq!(
        host.state().puppetmaster_gear_effects.captures(),
        captures,
        "paid glove capture survives unequip"
    );
    // Finite resource-deficit setup, using existing PET cost/damage producers.
    // Owner is full so accepted Rest must depend on real missing PET resources.
    let mut cp = host.checkpoint();
    cp.health.hp = world_core::authority::checkpoint_resource_caps(&cp).hp;
    assert_eq!(cp.pets.player_mut().receive_damage(50), 50);
    assert!(cp.pets.player_mut().spend_mp(50));
    host.restore(cp.clone()).unwrap();
    let pet_before = host.state().pets.player();
    assert!(send(&mut host, Command::Rest));
    step(&mut host, 600);
    assert_eq!(host.state().puppetmaster_gear_effects.rest_remaining(), 600);
    assert_eq!(host.state().pets.player().hp(), pet_before.hp());
    assert_eq!(host.state().pets.player().mp(), pet_before.mp());
    assert!(send(&mut host, Command::TogglePause));
    let frozen = Box::new(host.checkpoint());
    step(&mut host, 120);
    assert!(host.checkpoint() == *frozen);
    assert!(send(&mut host, Command::TogglePause));
    let first_saved = capture(&host, model);
    assert_eq!(first_saved.zone, first_saved.pets.player().scene());
    assert_eq!(
        first_saved.area_identity,
        first_saved.pets.player().population()
    );
    assert!(first_saved.pets.player().placed());
    first_saved.validate().unwrap();
    let profile = Profile::new("GearRest".into()).unwrap();
    let journal = Journal::new(&profile, first_saved.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&path, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let legacy = SaveStore::new(&path, first_saved.zone);
    legacy.write(first_saved.clone()).unwrap();
    let first = store.load().unwrap().unwrap();
    assert_eq!(first.active(), legacy.read().unwrap());
    assert_eq!(
        &fs::read(store.path()).unwrap()[8..12],
        &124u32.to_le_bytes()
    );
    let mut resumed = Box::new(restore(station(), first.active()));
    assert!(resumed.checkpoint() == host.checkpoint());
    step(&mut host, 599);
    step(&mut resumed, 599);
    assert!(resumed.checkpoint() == host.checkpoint());
    assert_eq!(host.state().pets.player().hp(), pet_before.hp());
    assert_eq!(host.state().puppetmaster_gear_effects.rest_remaining(), 1);
    step(&mut host, 1);
    step(&mut resumed, 1);
    assert!(resumed.checkpoint() == host.checkpoint());
    assert_eq!(host.state().pets.player().hp(), pet_before.hp() + 13);
    assert_eq!(host.state().pets.player().mp(), pet_before.mp() + 15);
    assert!(host.state().health.resting.is_some());
    assert_eq!(host.state().puppetmaster_gear_effects.rest_remaining(), 600);
    step(&mut host, 240);
    step(&mut resumed, 240);
    assert!(resumed.checkpoint() == host.checkpoint());
    let second_saved = capture(&host, first_saved.clone());
    assert_eq!(second_saved.puppetmaster_gear_effects.rest_remaining(), 360);
    let candidate = first.checkpoint(second_saved.clone()).unwrap();
    store.commit(Some(first.revision()), &candidate).unwrap();
    legacy.write(second_saved.clone()).unwrap();
    let second = store.load().unwrap().unwrap();
    assert_eq!(second.active(), legacy.read().unwrap());
    let committed_bytes = fs::read(store.path()).unwrap();
    let mut cold = Box::new(restore(station(), second.active()));
    assert!(cold.checkpoint() == host.checkpoint());
    step(&mut host, 359);
    step(&mut cold, 359);
    assert!(cold.checkpoint() == host.checkpoint());
    assert_eq!(cold.state().pets.player().hp(), pet_before.hp() + 13);
    step(&mut host, 1);
    step(&mut cold, 1);
    assert!(cold.checkpoint() == host.checkpoint());
    assert_eq!(cold.state().pets.player().hp(), pet_before.hp() + 26);
    assert_eq!(cold.state().pets.player().mp(), pet_before.mp() + 30);
    assert_eq!(cold.state().wallet.gil(), 12_000);
    assert_eq!(cold.state().inventory, second_saved.inventory);
    assert_eq!(
        backups(&path),
        0,
        "live decay/Continue is not adoption migration"
    );
    assert!(send(&mut cold, Command::Rest));
    step(&mut cold, 1);
    let standing = capture(&cold, second_saved.clone());
    assert_eq!(standing.puppetmaster_gear_effects.rest_remaining(), 0);
    let mut stripped = standing.clone();
    stripped.puppetmaster_gear_effects = Default::default();
    assert!(second.checkpoint(stripped.clone()).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), committed_bytes);
    let old_cap = cold.state().resource_caps().hp;
    equip(&mut cold, Slot::Head, None);
    assert_eq!(cold.state().resource_caps().hp, old_cap - 10);
    assert_eq!(cold.state().health.hp, old_cap - 10);
    let hp = cold.state().pets.player().hp();
    let mp = cold.state().pets.player().mp();
    equip(&mut cold, Slot::Range, Some(Item::Animator));
    let lowered = pge::pet_caps(
        cold.state().puppetmaster_gear_effects,
        cold.state().career,
        cold.state().inventory,
        cold.state().puppetmaster,
        75,
        true,
    );
    assert_eq!(cold.state().pets.player().hp(), hp.min(lowered.hp));
    assert_eq!(cold.state().pets.player().mp(), mp.min(lowered.mp));
    let finite = cold.state().pets.player();
    equip(&mut cold, Slot::Range, Some(Item::AnimatorPlusOne));
    assert_eq!(cold.state().pets.player().hp(), finite.hp());
    assert_eq!(cold.state().pets.player().mp(), finite.mp());
    // Trusted ordinary travel adapter only: no full native road walk claim.
    let outgoing = capture(&cold, standing.clone());
    let destination = Box::new(
        super::puppetmaster_trial_source_record_tests::source_world()
            .with_party_ability_content(true)
            .unwrap()
            .with_puppetmaster_trial_runtime_content(true)
            .unwrap()
            .with_puppetmaster_gear_effects_content(true)
            .unwrap(),
    );
    let scene = destination.state().area.as_ref().unwrap().binding().scene;
    let base = crate::snapshot(
        destination.state(),
        scene,
        crate::saved_camera(&(outgoing.clone())),
    );
    let arrival = second.arrive(outgoing.clone(), base.clone()).unwrap();
    assert_eq!(
        arrival.puppetmaster_gear_effects,
        outgoing.puppetmaster_gear_effects
    );
    assert_eq!(arrival.health, outgoing.health);
    assert_eq!(arrival.magic, outgoing.magic);
    assert_eq!(arrival.pets.player().hp(), finite.hp());
    assert_eq!(arrival.pets.player().mp(), finite.mp());
    let candidate = second.travel(outgoing.clone(), arrival).unwrap();
    store.commit(Some(second.revision()), &candidate).unwrap();
    let away = Box::new(restore(
        *destination,
        store.load().unwrap().unwrap().active(),
    ));
    assert_eq!(
        away.state().puppetmaster_gear_effects,
        outgoing.puppetmaster_gear_effects
    );
    assert_eq!(backups(&path), 0);
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn puppetmaster_gear_effects_genuine_archived_paid_cure_refuses_adoption_without_clearing() {
    let path = root("archived-paid");
    // Explicit owned assembly/training eligibility. Move the quiet character
    // through the ordinary arrival adapter before any PET or spell admission.
    let mut eligibility = super::puppetmaster_master_actions_record_tests::eligible134();
    for component in [
        Component::ValoredgeKit,
        Component::SharpshotKit,
        Component::StormwakerKit,
        Component::SoulsootherHead,
    ] {
        assert!(eligibility
            .puppetmaster_rewards
            .acquire_component(component)
            .unwrap());
    }
    {
        let portable_data = eligibility.data_mut();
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
        eligibility.puppetmaster.award_skill(2, 75);
    }
    eligibility.health.hp = 1;
    let home = restore(station(), eligibility.clone());
    let mut camera = eligibility.clone();
    camera.zone = home.state().area.as_ref().unwrap().binding().scene;
    let quiet = capture(&home, camera.clone());
    let profile = Profile::new("GearPaid".into()).unwrap();
    let initial_journal = Journal::new(&profile, quiet.clone()).unwrap();
    let source = super::puppetmaster_trial_source_record_tests::source_world()
        .with_party_ability_content(true)
        .unwrap();
    let source_area = source.state().area.as_ref().unwrap().as_ref().clone();
    let base = crate::snapshot(
        source.state(),
        source_area.binding().scene,
        crate::saved_camera(&(quiet.clone())),
    );
    let arrival = initial_journal.arrive(quiet.clone(), base.clone()).unwrap();
    let travelled = initial_journal
        .travel(quiet.clone(), arrival.clone())
        .unwrap();
    let mut running = Box::new(restore(source, travelled.active()));
    assert!(send(
        &mut running,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    for _ in 0..1300 {
        step(&mut running, 1);
        if running
            .state()
            .puppetmaster_toolkit
            .player
            .pending
            .is_some()
        {
            break;
        }
    }
    let paid = capture(&running, arrival);
    assert!(paid.puppetmaster_toolkit.player.pending.is_some());
    assert!(paid.pets.player().pending().is_some());
    paid.validate().unwrap();
    // Exact old journal118 wire fixture: an archived real paid134 checkpoint
    // plus the active quiet Endracion record. No unsafe travel is executed or
    // claimed. Both original paid state and source metadata remain unchanged.
    assert_ne!(paid.zone, quiet.zone);
    let seed = Journal::new(&profile, quiet.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&path, &profile).unwrap();
    store.commit(None, &seed).unwrap();
    let original = fs::read(store.path()).unwrap();
    let mut archived = original[..48].to_vec();
    archived[8..12].copy_from_slice(&118u32.to_le_bytes());
    archived[12..16].copy_from_slice(&2u32.to_le_bytes());
    // Preserve the actual scene keys; journal indices use their sorted order,
    // independent of whichever fixture happens to have the smaller identity.
    let mut records = [&paid, &quiet];
    records.sort_by_key(|record| record.zone);
    for record in records {
        archived.extend(record.encode_extended(134));
    }
    archived.extend([0; 8]);
    rehash(&mut archived);
    fs::write(store.path(), &archived).unwrap();
    let current = store.load().unwrap().unwrap();
    assert_eq!(
        current
            .visited_worlds()
            .find(|record| record.zone == paid.zone)
            .unwrap(),
        paid.clone()
    );
    let area = station().state().area.as_ref().unwrap().as_ref().clone();
    let error = current
        .adopt_puppetmaster_gear_effects_from(quiet.clone(), &[area, source_area])
        .unwrap_err();
    assert_eq!(
        error,
        "Finish saved paid actions before PUP gear effects adoption"
    );
    assert_eq!(fs::read(store.path()).unwrap(), archived);
    assert_eq!(backups(&path), 0);
    assert_eq!(
        store
            .load()
            .unwrap()
            .unwrap()
            .visited_worlds()
            .find(|record| record.zone == paid.zone)
            .unwrap(),
        paid.clone()
    );
    fs::remove_dir_all(path).unwrap();
}
