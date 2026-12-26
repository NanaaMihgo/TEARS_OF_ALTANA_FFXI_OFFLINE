//! Analytical floors with checked source identities; never reads a player profile.
use super::*;
use crate::population_migration::{Change, Expansion};
use glam::{Vec2, Vec3};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    collision::CollisionWorld,
};

fn analytical_floor() -> CollisionWorld {
    CollisionWorld::new([
        [
            [-4096., 0., -4096.],
            [4096., 0., 4096.],
            [4096., 0., -4096.],
        ],
        [
            [-4096., 0., -4096.],
            [-4096., 0., 4096.],
            [4096., 0., 4096.],
        ],
    ])
}

struct Pack {
    before: Vec<Definition>,
    areas: Vec<Definition>,
    objectives: Vec<Option<world_core::area_objective::Definition>>,
    loot: Vec<Option<world_core::area_loot::Definition>>,
    collision: CollisionWorld,
}
impl Pack {
    fn new() -> Self {
        let collision = analytical_floor();
        let mut before = Vec::new();
        let mut areas = Vec::new();
        let mut objectives = Vec::new();
        let mut loot = Vec::new();
        for &(ordinal, scene, slot, entity_source, area_source) in BINDINGS {
            let binding = Binding {
                scene,
                area_ordinal: ordinal,
                entity_slot: slot,
                entity_source,
                area_source,
            };
            let specs = world_core::regional_content::actors(ordinal).unwrap();
            let mut actors = specs
                .iter()
                .map(|a| Actor {
                    id: a.id,
                    source_row: a.row,
                    name: a.name.clone(),
                    role: a.role,
                    home: Vec3::new(a.offset[0], 0., a.offset[1]),
                    radius: 0.3,
                    height: 1.8,
                })
                .collect::<Vec<_>>();
            // A checked existing actor in an unrelated world exercises unchanged
            // combat/motion records without borrowing a fake source actor ID.
            if ordinal == 100 {
                actors.push(Actor {
                    id: 0x0106_4006,
                    source_row: 6,
                    name: "Wild Rabbit".into(),
                    role: Role::Hostile,
                    home: Vec3::new(20., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                });
            }
            let area = Definition::new_with_spawn(binding, actors, Vec3::ZERO).unwrap();
            area.validate_scene(scene, &collision).unwrap();
            if !specs.is_empty() {
                before.push(Definition::new_with_spawn(binding, vec![], Vec3::ZERO).unwrap());
                objectives.push(world_core::regional_content::objective(&area).unwrap());
                loot.push(world_core::regional_content::loot(&area).unwrap());
            }
            areas.push(area);
        }
        assert_eq!(before.len(), 16);
        Self {
            before,
            areas,
            objectives,
            loot,
            collision,
        }
    }
    fn changes(&self) -> Vec<Change<'_>> {
        self.before
            .iter()
            .enumerate()
            .map(|(i, before)| Change {
                before,
                after: self
                    .areas
                    .iter()
                    .find(|a| a.binding().scene == before.binding().scene)
                    .unwrap(),
                collision: &self.collision,
                objective: None,
                loot: None,
                shop: None,
                expansion: Some(Expansion::Regional {
                    objective: self.objectives[i].as_ref(),
                    loot: self.loot[i].as_ref(),
                }),
            })
            .collect()
    }
    fn saved(&self, area: &Definition) -> Snapshot {
        let mut s = crate::save::tests::support_sample();
        s.career
            .adopt_encounters(world_core::jobs::ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            })
            .unwrap();
        s.zone = area.binding().scene;
        s.area_identity = area.identity();
        s.area_combat = world_core::area_combat::Population::new(area);
        s.area_motion =
            world_core::area_motion::Motion::from_population(area, &s.area_combat, None);
        s.position = [0.; 3];
        s.motion = Default::default();
        s.practice = None;
        s.area_objective = Default::default();
        s.area_loot = Default::default();
        s.area_shop = Default::default();
        if s.steal.enabled() {
            s.steal_claims = world_core::steal::Claims::new(area);
        }
        s.health.hp = 17;
        s.validate().unwrap();
        s
    }
}
struct Disk {
    root: PathBuf,
    store: Store,
}
impl Disk {
    fn new(profile: &Profile, journal: &Journal) -> Self {
        let root = std::env::temp_dir().join(format!(
            "ffxi-regional-migration-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            crate::test_dir_serial()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, profile).unwrap();
        store.commit(None, journal).unwrap();
        Self { root, store }
    }
    fn files(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files = fs::read_dir(&self.root)
            .unwrap()
            .map(|e| {
                let p = e.unwrap().path();
                (p.clone(), fs::read(p).unwrap())
            })
            .collect::<Vec<_>>();
        files.sort();
        files
    }
}
impl Drop for Disk {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

#[test]
fn regional_upgrade_requires_all_sixteen_exact_changes_and_every_catalog_area_before_any_write() {
    let pack = Pack::new();
    let changes = pack.changes();
    let profile = Profile::new("RegionalAtomic".into()).unwrap();
    let mut old = Journal::new(&profile, pack.saved(&pack.before[0])).unwrap();
    for area in [
        &pack.before[1],
        pack.areas
            .iter()
            .find(|a| a.binding().area_ordinal == 100)
            .unwrap(),
    ] {
        let source = old.active();
        let arrival = old.arrive(source.clone(), pack.saved(area)).unwrap();
        old = old.travel(source.clone(), arrival).unwrap();
    }
    let old = old.first_commit();
    let disk = Disk::new(&profile, &old);
    let original = disk.files();
    assert!(disk
        .store
        .upgrade_regions(1, &changes[..15], &pack.areas)
        .is_err());
    assert!(disk
        .store
        .upgrade_regions(1, &changes, &pack.areas[..83])
        .is_err());
    let mut malformed = changes;
    let last = malformed.len() - 1;
    let mut bad_actors = malformed[last].after.actors().to_vec();
    bad_actors[0].source_row += 1;
    let bad = Definition::new_with_spawn(malformed[last].after.binding(), bad_actors, Vec3::ZERO)
        .unwrap();
    malformed[last].after = &bad;
    assert!(disk
        .store
        .upgrade_regions(1, &malformed, &pack.areas)
        .is_err());
    assert_eq!(disk.files(), original);
    let changes = pack.changes();
    assert!(disk
        .store
        .upgrade_regions(1, &changes, &pack.areas)
        .unwrap());
    let current = disk.store.load().unwrap().unwrap();
    assert_eq!(current.revision(), 2);
    assert_eq!(current.world_count(), old.world_count());
    for mut record in current.visited_worlds() {
        let before = old.record(record.zone).unwrap();
        assert_eq!(record.wallet.gil(), before.wallet.gil());
        record.area_identity = before.area_identity;
        record.area_combat = before.area_combat;
        record.area_motion = before.area_motion;
        record.steal_claims = before.steal_claims;
        record.area_objective = before.area_objective;
        record.area_loot = before.area_loot;
        record.loot = before.loot;
        record.wallet = before.wallet;
        assert_eq!(&record, before);
    }
    let bytes = fs::read(disk.store.path()).unwrap();
    assert_eq!(Journal::decode(&bytes).unwrap(), current);
    let original_bytes = old.encode().unwrap();
    let backup = disk.store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        fingerprint(&original_bytes)
    ));
    assert_eq!(fs::read(backup).unwrap(), original_bytes);
    let published = disk.files();
    assert!(!disk
        .store
        .upgrade_regions(2, &changes, &pack.areas)
        .unwrap());
    assert!(disk
        .store
        .upgrade_regions(1, &changes, &pack.areas)
        .is_err());
    assert_eq!(disk.files(), published);
}

#[test]
fn regional_upgrade_refuses_unsafe_old_position_and_paid_cast_without_refund_or_disk_changes() {
    let pack = Pack::new();
    let changes = pack.changes();
    let profile = Profile::new("RegionalRefusal".into()).unwrap();
    let area = &pack.before[0];
    let target = changes[0].after.actors()[0].home;
    let mut blocked = pack.saved(area);
    // A new interactable must never be placed on a saved player. Choose the giver.
    blocked.position = changes[0]
        .after
        .actors()
        .iter()
        .find(|a| a.role == Role::Interactable)
        .unwrap()
        .home
        .to_array();
    let old = Journal::new(&profile, blocked).unwrap();
    let disk = Disk::new(&profile, &old);
    let files = disk.files();
    assert!(disk
        .store
        .upgrade_regions(1, &changes, &pack.areas)
        .is_err());
    assert_eq!(disk.files(), files);
    let mut paid = pack.saved(area);
    use world_core::spellbook::{Scroll, Spell};
    {
        let paid = paid.data_mut();
        paid.real_magic.adopt_support(paid.career)
    }
    .unwrap();
    assert!(paid.inventory.add(Scroll::Protect.item(), 1));
    assert!({
        let paid = paid.data_mut();
        paid.real_magic.learn_scroll(
            &mut paid.career,
            &mut paid.inventory,
            Scroll::Protect,
            paid.journey,
        )
    }
    .unwrap());
    let mp = paid.magic.mana;
    assert!({
        let paid = paid.data_mut();
        paid.real_magic
            .begin(Spell::Protect, None, paid.career, &mut paid.magic.mana)
    }
    .unwrap());
    assert!(paid.magic.mana < mp);
    let old = Journal::new(&profile, paid).unwrap();
    let disk = Disk::new(&profile, &old);
    let files = disk.files();
    assert!(disk
        .store
        .upgrade_regions(1, &changes, &pack.areas)
        .is_err());
    assert_eq!(disk.files(), files);
    let mut downed = pack.saved(area);
    downed.health.hp = 0;
    downed.position = target.to_array();
    let old = Journal::new(&profile, downed).unwrap();
    let disk = Disk::new(&profile, &old);
    let files = disk.files();
    assert!(disk
        .store
        .upgrade_regions(1, &changes, &pack.areas)
        .is_err());
    assert_eq!(disk.files(), files);
}

#[test]
fn cancelled_ranged_recovery_survives_regional_upgrade_and_is_not_reset_on_repeat() {
    let pack = Pack::new();
    let changes = pack.changes();
    // Reuse the complete Wave B builder, including job abilities, control,
    // afflictions, attributes, MEL1, timing, families, defenses and RSK1. Its
    // FireRanged command has already paid the last Pebble from real inventory.
    let (_, paid) = crate::save::tests::ranged_projectile_samples();
    let mut authority = crate::save::tests::field_magic_authority(paid.clone());
    // The fight ends at the home range, which this small floor holds.
    authority.set_chase_range(0.);
    use world_core::authority::{Command, Request};
    assert!(authority
        .receive(
            &Request {
                sequence: authority.next_sequence(),
                command: Command::CancelRanged,
            }
            .encode()
            .unwrap()
        )
        .unwrap());
    // Restore an admissible pose just inside the computed encounter radius,
    // then cross it through the ordinary motor. Restore correctly refuses an
    // already-outside active encounter, so only the movement tick owns exit.
    let opponent = authority.state().practice.unwrap().opponent.npc_id();
    let home = authority
        .state()
        .area
        .as_ref()
        .unwrap()
        .actor(opponent)
        .unwrap()
        .home;
    let radius = authority
        .state()
        .battle_group
        .movement_radius(opponent, paid.zone);
    let mut inside = authority.checkpoint();
    inside.position = home - Vec3::X * (radius - 0.001);
    authority.restore(inside.clone()).unwrap();
    assert!(authority
        .receive(
            &Request {
                sequence: authority.next_sequence(),
                command: Command::Input {
                    movement: Vec2::NEG_X,
                    yaw: 0.
                },
            }
            .encode()
            .unwrap()
        )
        .unwrap());
    authority.advance(1. / 60.).unwrap();
    assert_eq!(
        authority.state().practice.unwrap().outcome,
        world_core::practice::Outcome::Stopped
    );
    assert!(authority
        .receive(
            &Request {
                sequence: authority.next_sequence(),
                command: Command::Input {
                    movement: Vec2::ZERO,
                    yaw: 0.
                },
            }
            .encode()
            .unwrap()
        )
        .unwrap());
    let cancelled = crate::snapshot_checkpoint(
        &(authority.checkpoint()),
        paid.zone,
        crate::saved_camera(&(paid)),
    );
    assert_eq!(
        cancelled
            .inventory
            .count(world_core::inventory::Item::Pebble),
        0
    );
    assert!(cancelled.projectile.pending().is_none() && cancelled.projectile.busy());
    let recovery = cancelled.projectile;
    let profile = Profile::new("RegionalCancel".into()).unwrap();
    // Ordinary arrival carries the complete character into the checked empty
    // predecessor, clearing source encounter/companion poses without inventing
    // a second way to rebind individual shared policy records.
    let source = Journal::new(&profile, cancelled.clone()).unwrap();
    let mut s = source
        .arrive(cancelled.clone(), pack.saved(&pack.before[0]))
        .unwrap();
    assert_eq!(s.projectile, recovery);
    // Arrival correctly carries the source career too. The paid Wave B fixture
    // retains its legacy encounter policy, so adopt native encounters now that
    // its old encounter has ended, exactly as the other migration fixtures do.
    let resources = (
        s.health,
        s.magic,
        s.inventory,
        s.wallet,
        s.loot,
        s.projectile,
    );
    s.career
        .adopt_encounters(world_core::jobs::ChangeContext {
            alive: true,
            at_job_change_location: true,
            ..Default::default()
        })
        .unwrap();
    assert!(s.career.encounters_enabled());
    assert_eq!(
        (
            s.health,
            s.magic,
            s.inventory,
            s.wallet,
            s.loot,
            s.projectile
        ),
        resources
    );
    s.validate().unwrap();
    let old = Journal::new(&profile, s).unwrap();
    let disk = Disk::new(&profile, &old);
    assert!(disk
        .store
        .upgrade_regions(1, &changes, &pack.areas)
        .unwrap());
    assert_eq!(
        disk.store.load().unwrap().unwrap().active().projectile,
        recovery
    );
    assert!(!disk
        .store
        .upgrade_regions(2, &changes, &pack.areas)
        .unwrap());
    assert_eq!(
        disk.store.load().unwrap().unwrap().active().projectile,
        recovery
    );
}
#[test]
fn earned_regional_claim_and_two_visited_worlds_survive_idempotent_upgrade_and_reload() {
    use world_core::authority::{Authority, Command, Request};
    let pack = Pack::new();
    let changes = pack.changes();
    let profile = Profile::new("RegionalClaim".into()).unwrap();
    let north = pack
        .before
        .iter()
        .find(|a| a.binding().area_ordinal == 106)
        .unwrap();
    let south = pack
        .before
        .iter()
        .find(|a| a.binding().area_ordinal == 107)
        .unwrap();
    let mut north_save = pack.saved(north);
    north_save.health.hp = world_core::resources::caps(north_save.career).hp;
    let mut old = Journal::new(&profile, north_save.clone()).unwrap();
    let source = old.active();
    let arrival = old.arrive(source.clone(), pack.saved(south)).unwrap();
    old = old.travel(source.clone(), arrival).unwrap();
    let source = old.active();
    let arrival = old.arrive(source.clone(), north_save).unwrap();
    old = old.travel(source.clone(), arrival).unwrap().first_commit();
    let disk = Disk::new(&profile, &old);
    assert!(disk
        .store
        .upgrade_regions(1, &changes, &pack.areas)
        .unwrap());
    let migrated = disk.store.load().unwrap().unwrap();
    let snapshot = migrated.active();
    let area = std::sync::Arc::new(
        pack.areas
            .iter()
            .find(|a| a.binding().area_ordinal == 106)
            .unwrap()
            .clone(),
    );
    let objective = std::sync::Arc::new(
        world_core::regional_content::objective(&area)
            .unwrap()
            .unwrap(),
    );
    let loot = std::sync::Arc::new(world_core::regional_content::loot(&area).unwrap().unwrap());
    let mut authority = Authority::new_area_with_objective(
        analytical_floor(),
        Vec2::ZERO,
        area.binding().scene,
        area.clone(),
        objective.clone(),
    )
    .unwrap()
    .with_area_loot(loot)
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap();
    authority
        .restore(crate::checkpoint(&(snapshot.clone())))
        .unwrap();
    let send = |host: &mut Authority, command| {
        let bytes = Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()
        .unwrap();
        assert!(host.receive(&bytes).unwrap());
    };
    let pose = |host: &mut Authority, id| {
        let mut cp = host.checkpoint();
        cp.position = host
            .state()
            .npcs
            .iter()
            .find(|npc| npc.id == id)
            .unwrap()
            .position
            + Vec3::Z * 1.2;
        host.restore(cp).unwrap();
    };
    let region = world_core::regional_content::region(106).unwrap();
    pose(&mut authority, region.giver);
    send(&mut authority, Command::SelectTarget(Some(region.giver)));
    send(&mut authority, Command::Interact);
    send(&mut authority, Command::CloseDialogue);
    assert_eq!(
        authority.state().area_objective.phase(),
        world_core::area_objective::Phase::Active
    );
    for actor in area
        .actors()
        .iter()
        .filter(|a| a.role == Role::Hostile)
        .take(3)
    {
        pose(&mut authority, actor.id);
        send(&mut authority, Command::SelectTarget(Some(actor.id)));
        send(&mut authority, Command::Engage);
        for _ in 0..1800 {
            if authority.state().practice.is_some_and(|r| !r.active()) {
                break;
            }
            authority.advance(1. / 60.).unwrap();
        }
        assert_eq!(
            authority.state().practice.unwrap().outcome,
            world_core::practice::Outcome::Won
        );
    }
    assert_eq!(
        authority.state().area_objective.phase(),
        world_core::area_objective::Phase::Ready
    );
    pose(&mut authority, region.giver);
    send(&mut authority, Command::SelectTarget(Some(region.giver)));
    let earned = authority.state().wallet.gil();
    send(&mut authority, Command::Interact);
    assert_eq!(
        authority.state().area_objective.phase(),
        world_core::area_objective::Phase::Claimed
    );
    assert_eq!(authority.state().wallet.gil(), earned + region.reward_gil);
    let claimed = crate::snapshot_checkpoint(
        &(authority.checkpoint()),
        snapshot.zone,
        crate::saved_camera(&(snapshot.clone())),
    );
    let next = migrated.checkpoint(claimed.clone()).unwrap();
    disk.store.commit(Some(2), &next).unwrap();
    let files = disk.files();
    assert!(!disk
        .store
        .upgrade_regions(next.revision(), &changes, &pack.areas)
        .unwrap());
    assert_eq!(disk.files(), files);
    let reloaded = disk.store.load().unwrap().unwrap();
    assert_eq!(reloaded.world_count(), 2);
    assert_eq!(reloaded.active(), claimed.clone());
    assert_eq!(
        reloaded.active().area_objective.phase(),
        world_core::area_objective::Phase::Claimed
    );
    // The objectives' record has a file of its own; the journal's bytes hold
    // the rest.
    let bytes = reloaded.encode().unwrap();
    assert_eq!(Journal::decode(&bytes).unwrap().encode().unwrap(), bytes);
}

#[test]
fn current_minimal_loot_policy_and_service_free_town_are_no_op_without_northern_adoption() {
    let pack = Pack::new();
    let changes = pack.changes();
    for ordinal in [173, 80] {
        let area = pack
            .areas
            .iter()
            .find(|area| area.binding().area_ordinal == ordinal)
            .unwrap();
        let mut saved = pack.saved(area);
        saved.area_objective = world_core::regional_content::objective(area)
            .unwrap()
            .as_ref()
            .map(world_core::area_objective::Progress::new)
            .unwrap_or_default();
        if let Some(loot) = world_core::regional_content::loot(area).unwrap() {
            saved.area_loot = world_core::area_loot::Binding::new(&loot);
            saved.loot = loot
                .prepare_pool(Default::default(), saved.progression.wins)
                .unwrap();
            saved.wallet = saved.wallet.prepare();
        }
        assert!(!saved.loot.northern_enabled());
        let profile = Profile::new(if ordinal == 173 {
            "RegionCurrentCamp".into()
        } else {
            "RegionCurrentTown".into()
        })
        .unwrap();
        let old = Journal::new(&profile, saved.clone()).unwrap();
        let disk = Disk::new(&profile, &old);
        let files = disk.files();
        assert!(!disk
            .store
            .upgrade_regions(1, &changes, &pack.areas)
            .unwrap());
        assert_eq!(disk.files(), files);
        assert_eq!(disk.store.load().unwrap().unwrap().active(), saved);
    }
}

// Retained small area-header bindings, not synthetic actor identities.
const BINDINGS: &[(u16, u64, u32, u64, u64)] = &[
    (
        230,
        0x6ed946f79fedf682,
        6950,
        0x774b50585c2e83bf,
        0xb297813519156883,
    ),
    (
        100,
        0xcf4bef0af0fb23d6,
        6820,
        0x7dcddee8ec7d395d,
        0xb297813519156883,
    ),
    (
        101,
        0x08ec3df35480439d,
        6821,
        0x419ec8097483377a,
        0xb297813519156883,
    ),
    (
        102,
        0x0665d6aeb5ff364f,
        6822,
        0x120c72e03f88cdbb,
        0xb297813519156883,
    ),
    (
        103,
        0x687abf25c0e09539,
        6823,
        0x78e4fa46eff9ce93,
        0xb297813519156883,
    ),
    (
        190,
        0xa2b942d067711050,
        6910,
        0x6879f33c1f84fd4b,
        0xb297813519156883,
    ),
    (
        231,
        0x572c254b7c1962fe,
        6951,
        0x95f42415785cab75,
        0xb297813519156883,
    ),
    (
        140,
        0xd72976f6a6d43419,
        6860,
        0x9f233ab319bd8dd7,
        0xb297813519156883,
    ),
    (
        248,
        0x553c9e55254afb90,
        6968,
        0x34d461e733a596ec,
        0xb297813519156883,
    ),
    (
        193,
        0xf8952d4519207742,
        6913,
        0xb8c0b83b3a08bd6f,
        0xb297813519156883,
    ),
    (
        104,
        0xe6fb37a00ae36096,
        6824,
        0x134e44fb951bcd61,
        0xb297813519156883,
    ),
    (
        149,
        0x5b81d2fa1503f56c,
        6869,
        0x0a6d414d88864f11,
        0xb297813519156883,
    ),
    (
        233,
        0x0d12fc6a4be1b29e,
        6953,
        0xa66beee9b56781a6,
        0xb297813519156883,
    ),
    (
        237,
        0x3746dc82fd448003,
        6957,
        0xe9dc6dc1b441f0b3,
        0xb297813519156883,
    ),
    (
        241,
        0xb282724e22d97505,
        6961,
        0xf613475e15a7edc3,
        0xb297813519156883,
    ),
    (
        242,
        0x663cdef31c570459,
        6962,
        0xe83e7a9accd2bd65,
        0xb297813519156883,
    ),
    (
        145,
        0x821dac2c5cbe1c49,
        6865,
        0x694248c40645f80a,
        0xb297813519156883,
    ),
    (
        105,
        0xa091a9722cc49366,
        6825,
        0x268d3cf506987ba3,
        0xb297813519156883,
    ),
    (
        106,
        0xf6b251d1d185ee08,
        6826,
        0x8685e7a0f87d4fe5,
        0xb297813519156883,
    ),
    (
        107,
        0x383e4d258d71074b,
        6827,
        0xba208fac3f3a8b02,
        0xb297813519156883,
    ),
    (
        108,
        0xc96bf09b213c4370,
        6828,
        0x4943a6ade2f6a919,
        0xb297813519156883,
    ),
    (
        109,
        0x36857455dd9d9b7f,
        6829,
        0x115d30c2779b78cf,
        0xb297813519156883,
    ),
    (
        110,
        0xb9c5bff5e3549c3f,
        6830,
        0xcdd35bf136ed07b2,
        0xb297813519156883,
    ),
    (
        115,
        0x2a5e43a10318d4b0,
        6835,
        0x4b8b1e973cb37e45,
        0xb297813519156883,
    ),
    (
        116,
        0x280b6c8f44184ac5,
        6836,
        0x8b70528f35e4d048,
        0xb297813519156883,
    ),
    (
        117,
        0x9985c86aab59fa57,
        6837,
        0x23aea9da61778993,
        0xb297813519156883,
    ),
    (
        119,
        0xdb606760aaa4ce4f,
        6839,
        0xeed47cf8bc2784f9,
        0xb297813519156883,
    ),
    (
        120,
        0x4ffba83dca0aae73,
        6840,
        0xda630fd54aa3ea29,
        0xb297813519156883,
    ),
    (
        126,
        0xd7aceceaf2bda572,
        6846,
        0x58ced0f5e5a9f858,
        0xb297813519156883,
    ),
    (
        235,
        0xe1a49c5ea96709b8,
        6955,
        0x2e6e476cafec5c77,
        0xb297813519156883,
    ),
    (
        236,
        0x661a45b82e2cbb74,
        6956,
        0xf5cf6fc98c2cdc5b,
        0xb297813519156883,
    ),
    (
        239,
        0x3452d978469f9ab1,
        6959,
        0x369e8d4ab7c67935,
        0xb297813519156883,
    ),
    (
        244,
        0x111d066161cdef72,
        6964,
        0xe41a18375bdaaea8,
        0xb297813519156883,
    ),
    (
        245,
        0x2a9eea5c12d29aea,
        6965,
        0x4e21cfd0032e2400,
        0xb297813519156883,
    ),
    (
        246,
        0xc89eb4d32409a24a,
        6966,
        0x13f329e4a26de670,
        0xb297813519156883,
    ),
    (
        238,
        0x3ac6b9183c1a0c75,
        6958,
        0x09318da056e7f2c8,
        0xb297813519156883,
    ),
    (
        240,
        0x6fe162ddb570a3c9,
        6960,
        0x1bd313e0a14f06b0,
        0xb297813519156883,
    ),
    (
        143,
        0x52b6393be503bd2d,
        6863,
        0x9ea3aacddf6b4693,
        0xb297813519156883,
    ),
    (
        144,
        0x03e8c227488672ed,
        6864,
        0x09d02723d7b70638,
        0xb297813519156883,
    ),
    (
        146,
        0x294e4a17fa8580c9,
        6866,
        0xaaf67d53aaaec79c,
        0xb297813519156883,
    ),
    (
        184,
        0x9eb3f377f2980432,
        6904,
        0xe288272489433961,
        0xb297813519156883,
    ),
    (
        157,
        0xad294b53e22c3eeb,
        6877,
        0x099aff0f6093b1fb,
        0xb297813519156883,
    ),
    (
        158,
        0x8e6ea40c46459e62,
        6878,
        0x97e7b34b26cac8b1,
        0xb297813519156883,
    ),
    (
        147,
        0x1df35773f15687bf,
        6867,
        0xbd42e19ac7d3699e,
        0xb297813519156883,
    ),
    (
        148,
        0x23340e3d1e2ffa4f,
        6868,
        0x941c213679d211b9,
        0xb297813519156883,
    ),
    (
        150,
        0xfb88881357052adf,
        6870,
        0x0c6284be99a14aa4,
        0xb297813519156883,
    ),
    (
        151,
        0xa8ab6ab86e29b4c2,
        6871,
        0xe331698746723be9,
        0xb297813519156883,
    ),
    (
        152,
        0x5342757e367e5f73,
        6872,
        0x990b68f95c2f1136,
        0xb297813519156883,
    ),
    (
        166,
        0x13e8808e6d7c751e,
        6886,
        0x7fdb11e536238a56,
        0xb297813519156883,
    ),
    (
        111,
        0x881614c45baf2645,
        6831,
        0x17513c4918c02de8,
        0xb297813519156883,
    ),
    (
        204,
        0xbc63a66ff9af8d4f,
        6924,
        0x1014c4ac4ac04e58,
        0xb297813519156883,
    ),
    (
        206,
        0x0a378f9139dca421,
        6926,
        0x3daafbdd208a5ea0,
        0xb297813519156883,
    ),
    (
        112,
        0x437e817dc1e85fd4,
        6832,
        0x58e122bd437515df,
        0xb297813519156883,
    ),
    (
        161,
        0xa53d8dc40d16c5ce,
        6881,
        0x013d6b7767076930,
        0xb297813519156883,
    ),
    (
        162,
        0x274d398973d8dfb2,
        6882,
        0x211c82d59efad3c7,
        0xb297813519156883,
    ),
    (
        165,
        0x26b5c1741d6a90be,
        6885,
        0x199fb5ac59bbc698,
        0xb297813519156883,
    ),
    (
        195,
        0xddaa769f855aea7a,
        6915,
        0x745ea17287293fe0,
        0xb297813519156883,
    ),
    (
        197,
        0x6a011facbf0a8302,
        6917,
        0x0f6ce389c5297591,
        0xb297813519156883,
    ),
    (
        200,
        0xdf52c41f8cc480f4,
        6920,
        0xcd34c4cdaea2fddb,
        0xb297813519156883,
    ),
    (
        243,
        0x6939162fc69bc198,
        6963,
        0x2519887fbf70b077,
        0xb297813519156883,
    ),
    (
        232,
        0x556498529daeacb1,
        6952,
        0x64f2565560fda90e,
        0xb297813519156883,
    ),
    (
        234,
        0xb719ea50f241525e,
        6954,
        0xcc01dd1833935d3c,
        0xb297813519156883,
    ),
    (
        249,
        0x4b6046c4af630ef5,
        6969,
        0xc1c16e415a05bceb,
        0xb297813519156883,
    ),
    (
        118,
        0x80053aa18a0611f2,
        6838,
        0x28df00abfbda3b74,
        0xb297813519156883,
    ),
    (
        172,
        0x3f10e1c170026209,
        6892,
        0x70db53a21dfde051,
        0xb297813519156883,
    ),
    (
        173,
        0x60e8270e1e1b2b82,
        6893,
        0x9a5f83e1a6839cab,
        0xb297813519156883,
    ),
    (
        114,
        0x873dd61f09a8cfc1,
        6834,
        0x684ad1a12ed36532,
        0xb297813519156883,
    ),
    (
        125,
        0xa9ba97063f31e164,
        6845,
        0x8d35687d5bb54f54,
        0xb297813519156883,
    ),
    (
        141,
        0xcfd473ec62061a0d,
        6861,
        0x0fcd04a827e39ff6,
        0xb297813519156883,
    ),
    (
        142,
        0x73c0718eab8b4676,
        6862,
        0x607e72dd9e5403c5,
        0xb297813519156883,
    ),
    (
        139,
        0x252b522bafc04686,
        6859,
        0x2667ffb395626ba2,
        0xb297813519156883,
    ),
    (
        167,
        0x2071f8221c0843b4,
        6887,
        0x6da846022d819e24,
        0xb297813519156883,
    ),
    (
        208,
        0x4573d0275e174fe5,
        6928,
        0xd87ee4f5407754c4,
        0xb297813519156883,
    ),
    (
        250,
        0x801b308e3376f92b,
        6970,
        0x26584cf985918678,
        0xb297813519156883,
    ),
    (
        123,
        0x9f415bf6bd030ef9,
        6843,
        0x9787ca77b996f308,
        0xb297813519156883,
    ),
    (
        124,
        0xbb3e532dd5cd2cbb,
        6844,
        0x2a706884425c5f3b,
        0xb297813519156883,
    ),
    (
        159,
        0xfcd4da5f7e9ee3ec,
        6879,
        0x08788ba39c8adf89,
        0xb297813519156883,
    ),
    (
        174,
        0xdf22ada5737fe3f7,
        6894,
        0x5017e7c85779427d,
        0xb297813519156883,
    ),
    (
        113,
        0x00c332c8807e0d77,
        6833,
        0x0ea461369b72f178,
        0xb297813519156883,
    ),
    (
        128,
        0x6f1bc5d7eb99c23a,
        6848,
        0x0ebe5bbbb964f4b1,
        0xb297813519156883,
    ),
    (
        80,
        0x102861f8f31e73ca,
        6800,
        0xb194afe6fac2a57f,
        0xb297813519156883,
    ),
    (
        82,
        0x6c2b539d0175829a,
        6802,
        0x03f11549384bb2e4,
        0xb297813519156883,
    ),
    (
        90,
        0x133dc966cca2348f,
        6810,
        0xb19d430f465faa79,
        0xb297813519156883,
    ),
    (
        97,
        0xdf3bfd77a8484736,
        6817,
        0xc01c91a09d4d2e43,
        0xb297813519156883,
    ),
];
