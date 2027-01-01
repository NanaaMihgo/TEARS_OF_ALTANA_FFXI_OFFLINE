//! `source_rebase`: a save of an area moves to the same area rebuilt from a
//! patched install (other table fingerprints, a renamed row, a left-out
//! actor), and every other difference is refused without touching the save.
//! Synthetic areas over an analytical floor, saves in a new temporary folder
//! of the test's own; never reads a player profile.
use super::*;
use crate::source_rebase::{Change, Pair};
use glam::Vec3;
use world_core::{
    area::{Actor, Binding, Definition, Role},
    area_loot::{self, Drop as LootDrop, Material},
    collision::CollisionWorld,
};

const SCENE: u64 = 0x5eed_0000_0000_0001;
const KEPT: u32 = 0x0106_600d;
const GONE: u32 = 0x0106_600e;
const TOWNSFOLK: u32 = 0x0106_6010;

fn floor() -> CollisionWorld {
    CollisionWorld::new([
        [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
        [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
    ])
}

fn actor(id: u32, row: u32, name: &str, x: f32, role: Role) -> Actor {
    Actor {
        id,
        source_row: row,
        name: name.into(),
        home: Vec3::new(x, 0., 5.),
        radius: 0.3,
        height: 1.2,
        role,
    }
}

/// The area as the reference install gives it.
fn before() -> Definition {
    Definition::new_with_spawn(
        Binding {
            scene: SCENE,
            area_ordinal: 102,
            entity_slot: 6822,
            entity_source: 91,
            area_source: 92,
        },
        vec![
            actor(KEPT, 13, "Akbaba", 5., Role::Hostile),
            actor(GONE, 14, "Ghoul", 9., Role::Hostile),
            actor(TOWNSFOLK, 16, "Townsfolk", -5., Role::Interactable),
        ],
        Vec3::ZERO,
    )
    .unwrap()
}

/// The same area from a patched install: both table fingerprints changed
/// (rows appended elsewhere), one actor renamed and moved to another row,
/// and `GONE` left out (its id no longer resolves).
fn after() -> Definition {
    Definition::new_with_spawn(
        Binding {
            entity_source: 93,
            area_source: 94,
            ..before().binding()
        },
        vec![
            actor(KEPT, 13, "Akbaba", 5., Role::Hostile),
            actor(TOWNSFOLK, 17, "Townsperson", -5., Role::Interactable),
        ],
        Vec3::ZERO,
    )
    .unwrap()
}

fn saved(area: &Definition) -> Snapshot {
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
    // The kept hostile and the left-out one were both defeated a while ago.
    let mut timers = s.area_combat.encode();
    timers[20..22].copy_from_slice(&500u16.to_le_bytes());
    timers[28..30].copy_from_slice(&400u16.to_le_bytes());
    s.area_combat = world_core::area_combat::Population::decode(&timers).unwrap();
    s.area_motion = world_core::area_motion::Motion::from_population(area, &s.area_combat, None);
    s.position = [0., 0., -3.];
    s.motion = Default::default();
    s.practice = None;
    s.area_objective = Default::default();
    s.area_loot = Default::default();
    s.area_shop = Default::default();
    if s.steal.enabled() {
        s.steal_claims = world_core::steal::Claims::new(area);
    }
    s.validate().unwrap();
    s
}

struct Disk {
    root: PathBuf,
    store: Store,
}
impl Disk {
    fn new(profile: &Profile, journal: &Journal) -> Self {
        let root = std::env::temp_dir().join(format!(
            "ffxi-source-rebase-{}-{}-{}",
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

fn change<'a>(
    before: &'a Definition,
    after: &'a Definition,
    floor: &'a CollisionWorld,
) -> Change<'a> {
    Change {
        before,
        after,
        collision: floor,
        objective: Pair::default(),
        loot: Pair::default(),
        shop: Pair::default(),
    }
}

#[test]
fn a_rebuilt_area_keeps_the_character_and_drops_only_left_out_actor_state() {
    let (before, after, floor) = (before(), after(), floor());
    let c = change(&before, &after, &floor);
    c.validate().unwrap();
    assert_eq!(c.left_out(), vec![GONE]);
    let profile = Profile::new("Rebase".into()).unwrap();
    let old = Journal::new(&profile, saved(&before))
        .unwrap()
        .first_commit();
    let disk = Disk::new(&profile, &old);
    let original_bytes = fs::read(disk.store.path()).unwrap();
    assert!(disk
        .store
        .rebase_sources(&[change(&before, &after, &floor)])
        .unwrap());
    let current = disk.store.load().unwrap().unwrap();
    assert_eq!(current.revision(), old.revision() + 1);
    let record = current.record(SCENE).unwrap();
    let prior = old.record(SCENE).unwrap();
    assert_eq!(record.area_identity, after.identity());
    assert_eq!(record.area_combat.remaining(KEPT), Some(500));
    assert_eq!(record.area_combat.remaining(GONE), None);
    assert!(record.area_motion.pose(GONE).is_none());
    assert_eq!(record.area_motion.pose(KEPT), prior.area_motion.pose(KEPT));
    // Everything else is the predecessor record, the character exactly.
    let mut same = record.clone();
    same.area_identity = prior.area_identity;
    same.area_combat = prior.area_combat;
    same.area_motion = prior.area_motion;
    same.steal_claims = prior.steal_claims;
    same.fire_witness = prior.fire_witness.clone();
    assert_eq!(&same, prior);
    // The exact predecessor backup.
    let backup = disk.store.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        old.revision(),
        fingerprint(&original_bytes)
    ));
    assert_eq!(fs::read(backup).unwrap(), original_bytes);
    // Already moved: a true no-op.
    let published = disk.files();
    assert!(!disk
        .store
        .rebase_sources(&[change(&before, &after, &floor)])
        .unwrap());
    assert_eq!(disk.files(), published);
}

#[test]
fn an_actor_the_new_build_moved_stands_at_its_new_home() {
    let (before, floor) = (before(), floor());
    let mut actors = after().actors().to_vec();
    actors[0].home = Vec3::new(20., 0., -12.);
    let after =
        Definition::new_with_spawn(after().binding(), actors, after().spawn().unwrap()).unwrap();
    let c = change(&before, &after, &floor);
    c.validate().unwrap();
    assert_eq!(c.relocated(), vec![KEPT]);
    let profile = Profile::new("RebaseMoved".into()).unwrap();
    let old = Journal::new(&profile, saved(&before))
        .unwrap()
        .first_commit();
    // The saved pose is at the old home.
    assert_eq!(
        old.record(SCENE)
            .unwrap()
            .area_motion
            .pose(KEPT)
            .unwrap()
            .position,
        before.actor(KEPT).unwrap().home
    );
    let disk = Disk::new(&profile, &old);
    assert!(disk
        .store
        .rebase_sources(&[change(&before, &after, &floor)])
        .unwrap());
    let current = disk.store.load().unwrap().unwrap();
    let record = current.record(SCENE).unwrap();
    assert_eq!(record.area_identity, after.identity());
    let pose = record.area_motion.pose(KEPT).unwrap();
    assert_eq!(pose.position, Vec3::new(20., 0., -12.));
    // Its respawn timer is kept.
    assert_eq!(record.area_combat.remaining(KEPT), Some(500));
}

#[test]
fn only_install_derived_differences_are_accepted() {
    let (before, floor) = (before(), floor());
    let base = after();
    let rebuild = |edit: &dyn Fn(&mut Binding, &mut Vec<Actor>, &mut Vec3)| {
        let mut binding = base.binding();
        let mut actors = base.actors().to_vec();
        let mut spawn = base.spawn().unwrap();
        edit(&mut binding, &mut actors, &mut spawn);
        Definition::new_with_spawn(binding, actors, spawn).unwrap()
    };
    let refused = [
        // Another zone file.
        rebuild(&|b, _, _| b.scene ^= 1),
        // Another area or name-table slot.
        rebuild(&|b, _, _| b.area_ordinal += 1),
        rebuild(&|b, _, _| b.entity_slot += 1),
        // Another entry point.
        rebuild(&|_, _, s| s.x = 1.),
        // An actor with another body or role.
        rebuild(&|_, a, _| a[0].radius = 0.4),
        rebuild(&|_, a, _| a[0].height = 1.4),
        rebuild(&|_, a, _| a[1].role = Role::Hostile),
        // An actor the previous build did not have.
        rebuild(&|_, a, _| a.push(actor(0x0106_6020, 30, "Newcomer", 12., Role::Interactable))),
    ];
    for after in &refused {
        assert!(change(&before, after, &floor).validate().is_err());
    }
    // Nothing changed: nothing to do.
    assert!(change(&before, &before, &floor).validate().is_err());
    // A refused change leaves the save exactly as it was.
    let profile = Profile::new("RebaseRefused".into()).unwrap();
    let old = Journal::new(&profile, saved(&before))
        .unwrap()
        .first_commit();
    let disk = Disk::new(&profile, &old);
    let original = disk.files();
    for after in &refused {
        assert!(disk
            .store
            .rebase_sources(&[change(&before, after, &floor)])
            .is_err());
        assert_eq!(disk.files(), original);
    }
    // A save of another area is not this change's: untouched, no error.
    let other = rebuild(&|b, _, _| b.entity_source = 95);
    let unrelated = Change {
        before: &other,
        ..change(&before, &base, &floor)
    };
    assert!(!disk.store.rebase_sources(&[unrelated]).unwrap());
    assert_eq!(disk.files(), original);
}

#[test]
fn a_rest_ends_and_a_save_in_a_cast_or_using_a_left_out_drop_is_refused_untouched() {
    let (before, after, floor) = (before(), after(), floor());
    let profile = Profile::new("RebaseBusy".into()).unwrap();
    let mut resting = saved(&before);
    resting.health.resting = Some(0);
    let mut jumping = resting.clone();
    let old = Journal::new(&profile, resting).unwrap().first_commit();
    let disk = Disk::new(&profile, &old);
    // Autosave saves a rest; the character stands up in the new build.
    assert!(disk
        .store
        .rebase_sources(&[change(&before, &after, &floor)])
        .unwrap());
    let moved = disk.store.load().unwrap().unwrap();
    let moved = moved.record(after.binding().scene).unwrap();
    assert_eq!(moved.area_identity, after.identity());
    assert_eq!(moved.health.resting, None);
    drop(disk);
    jumping.health.hp = 0;
    jumping.health.resting = None;
    let old = Journal::new(&profile, jumping).unwrap().first_commit();
    let disk = Disk::new(&profile, &old);
    let original = disk.files();
    let error = disk
        .store
        .rebase_sources(&[change(&before, &after, &floor)])
        .unwrap_err();
    assert!(error.contains("previous build"), "{error}");
    assert_eq!(disk.files(), original);
    drop(disk);

    // The left-out actor dropped loot the save is bound to: the new build's
    // loot lost its row, so the save stays with the previous build.
    let offers = |area: &Definition, ids: &[u32]| {
        area_loot::Definition::new(
            area,
            ids.iter()
                .map(|&actor| LootDrop {
                    actor,
                    material: Material::RabbitHide,
                    count: 1,
                })
                .collect(),
        )
        .unwrap()
    };
    let loot_before = offers(&before, &[KEPT, GONE]);
    let loot_after = offers(&after, &[KEPT]);
    let mut s = saved(&before);
    s.area_loot = area_loot::Binding::new(&loot_before);
    s.loot = loot_before
        .prepare_pool(s.loot, s.progression.wins)
        .unwrap();
    s.wallet = s.wallet.prepare();
    s.validate().unwrap();
    let profile = Profile::new("RebaseLoot".into()).unwrap();
    let old = Journal::new(&profile, s).unwrap().first_commit();
    let disk = Disk::new(&profile, &old);
    let original = disk.files();
    let with_loot = |after_loot| Change {
        loot: Pair {
            before: Some(&loot_before),
            after: after_loot,
        },
        ..change(&before, &after, &floor)
    };
    let error = disk
        .store
        .rebase_sources(&[with_loot(Some(&loot_after))])
        .unwrap_err();
    assert!(error.contains("loot changed"), "{error}");
    assert!(disk.store.rebase_sources(&[with_loot(None)]).is_err());
    assert_eq!(disk.files(), original);
    // Without the left-out drop the same loot moves with the save.
    let kept_before = offers(&before, &[KEPT]);
    let mut s = saved(&before);
    s.area_loot = area_loot::Binding::new(&kept_before);
    s.loot = kept_before
        .prepare_pool(s.loot, s.progression.wins)
        .unwrap();
    s.wallet = s.wallet.prepare();
    let profile = Profile::new("RebaseKeptLoot".into()).unwrap();
    let old = Journal::new(&profile, s).unwrap().first_commit();
    let disk = Disk::new(&profile, &old);
    let c = Change {
        loot: Pair {
            before: Some(&kept_before),
            after: Some(&loot_after),
        },
        ..change(&before, &after, &floor)
    };
    assert!(disk.store.rebase_sources(&[c]).unwrap());
    let record = disk
        .store
        .load()
        .unwrap()
        .unwrap()
        .record(SCENE)
        .unwrap()
        .clone();
    assert_eq!(record.area_loot, area_loot::Binding::new(&loot_after));
}
