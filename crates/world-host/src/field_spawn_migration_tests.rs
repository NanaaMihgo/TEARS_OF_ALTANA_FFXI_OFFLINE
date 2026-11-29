//! re749: the field spawn journal upgrade over analytical floors (a pad
//! under each authored spawn home); never reads a player profile.
use super::*;
use crate::population_migration::{Change, Expansion};
use glam::Vec3;
use world_core::{
    area::{Binding, Definition},
    collision::CollisionWorld,
};

const ENTRY: Vec3 = Vec3::new(0., -500., 0.);

fn pad(c: Vec3, half: f32) -> [[[f32; 3]; 3]; 2] {
    let (a, b) = (c - Vec3::new(half, 0., half), c + Vec3::new(half, 0., half));
    [
        [[a.x, c.y, a.z], [b.x, c.y, b.z], [b.x, c.y, a.z]],
        [[a.x, c.y, a.z], [a.x, c.y, b.z], [b.x, c.y, b.z]],
    ]
}

/// A zone with field spawns, its empty predecessor and the grown area.
fn fixture() -> (Definition, Definition, CollisionWorld) {
    let table = world_core::field_spawns::table().unwrap();
    let zone = table
        .iter()
        .map(|s| s.zone)
        .find(|z| world_core::regional_content::region(*z).is_none())
        .expect("a field spawn zone");
    let scene = world_core::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .map_or(0x5eed_0000 + u64::from(zone), |l| l.scene);
    let binding = Binding {
        scene,
        area_ordinal: zone,
        entity_slot: 6720 + u32::from(zone),
        entity_source: 71,
        area_source: 72,
    };
    let before = Definition::new_with_spawn(binding, vec![], ENTRY).unwrap();
    let after = world_core::field_spawns::extend(&before).unwrap().unwrap();
    let mut triangles = Vec::new();
    triangles.extend(pad(ENTRY, 20.));
    for actor in after.actors() {
        triangles.extend(pad(actor.home, 1.));
    }
    let collision = CollisionWorld::new(triangles).for_scene(scene);
    before.validate_scene(scene, &collision).unwrap();
    after.validate_scene(scene, &collision).unwrap();
    (before, after, collision)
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
    s.area_motion = world_core::area_motion::Motion::from_population(area, &s.area_combat, None);
    s.position = ENTRY.to_array();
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
            "ffxi-field-spawn-migration-{}-{}-{}",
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
fn field_spawn_upgrade_grows_saved_populations_exactly_once_with_a_backup() {
    let (before, after, collision) = fixture();
    let change = Change {
        expansion: Some(Expansion::FieldSpawns),
        before: &before,
        after: &after,
        collision: &collision,
        objective: None,
        loot: None,
        shop: None,
    };
    change.validate().unwrap();
    // Any other growth is refused before the save is touched.
    let mut forged = after.actors().to_vec();
    forged.pop();
    let forged = before.extend_actors(forged).unwrap();
    let bad = Change {
        after: &forged,
        ..Change {
            expansion: Some(Expansion::FieldSpawns),
            before: &before,
            after: &after,
            collision: &collision,
            objective: None,
            loot: None,
            shop: None,
        }
    };
    assert!(bad.validate().is_err());
    let profile = Profile::new("FieldSpawns".into()).unwrap();
    let old = Journal::new(&profile, saved(&before))
        .unwrap()
        .first_commit();
    let disk = Disk::new(&profile, &old);
    let original = disk.files();
    assert!(disk.store.upgrade_field_spawns(1, &[bad]).is_err());
    assert!(disk
        .store
        .upgrade_field_spawns(
            1,
            &[Change {
                expansion: None,
                ..change_copy(&change)
            }]
        )
        .is_err());
    assert_eq!(disk.files(), original);
    assert!(disk
        .store
        .upgrade_field_spawns(1, &[change_copy(&change)])
        .unwrap());
    let current = disk.store.load().unwrap().unwrap();
    assert_eq!(current.revision(), 2);
    let record = current.record(before.binding().scene).unwrap();
    assert_eq!(record.area_identity, after.identity());
    let hostiles = after.actors().len();
    assert_eq!(record.area_combat.ids().count(), hostiles);
    for actor in after.actors() {
        // re764: a slot's lottery NM starts waiting for its placeholder.
        if world_core::field_spawns::lottery(actor.id).is_some() {
            assert_eq!(
                record.area_combat.remaining(actor.id),
                Some(world_core::area_combat::LOTTERY_WAIT)
            );
        } else {
            assert!(record.area_combat.available(actor.id));
        }
        let pose = record.area_motion.pose(actor.id).unwrap();
        assert_eq!(pose.position, actor.home);
    }
    // Everything else is the predecessor record.
    let mut same = record.clone();
    let prior = old.record(before.binding().scene).unwrap();
    same.area_identity = prior.area_identity;
    same.area_combat = prior.area_combat;
    same.area_motion = prior.area_motion;
    same.steal_claims = prior.steal_claims;
    same.fire_witness = prior.fire_witness.clone();
    assert_eq!(&same, prior);
    let original_bytes = old.encode().unwrap();
    let backup = disk.store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        fingerprint(&original_bytes)
    ));
    assert_eq!(fs::read(backup).unwrap(), original_bytes);
    // Already current: a true no-op; a stale revision is refused.
    let published = disk.files();
    assert!(!disk
        .store
        .upgrade_field_spawns(2, &[change_copy(&change)])
        .unwrap());
    assert!(disk
        .store
        .upgrade_field_spawns(1, &[change_copy(&change)])
        .is_err());
    assert_eq!(disk.files(), published);
}

fn change_copy<'a>(c: &Change<'a>) -> Change<'a> {
    Change {
        expansion: c.expansion,
        before: c.before,
        after: c.after,
        collision: c.collision,
        objective: c.objective,
        loot: c.loot,
        shop: c.shop,
    }
}

/// re752: a journal136 holding a save154 record (TEL1 registrations, re751)
/// grows like a journal135 one, keeps its registrations and stays 136
/// (re772: or becomes 137 with a save155 record when the grown population
/// is above the inline 128 rows).
#[test]
fn field_spawn_upgrade_keeps_a_save154_warp_book() {
    use world_core::warp_network::{Key, Network};
    let (before, after, collision) = fixture();
    let change = Change {
        expansion: Some(Expansion::FieldSpawns),
        before: &before,
        after: &after,
        collision: &collision,
        objective: None,
        loot: None,
        shop: None,
    };
    let profile = Profile::new("FieldSpawnBook".into()).unwrap();
    let mut snapshot = saved(&before);
    snapshot.warp_book.register(Key {
        network: Network::HomePoint,
        index: 0,
    });
    snapshot.validate().unwrap();
    let old = Journal::new(&profile, snapshot).unwrap().first_commit();
    assert_eq!(old.encode().unwrap()[8..12], 136u32.to_le_bytes());
    let disk = Disk::new(&profile, &old);
    assert!(disk
        .store
        .upgrade_field_spawns(1, &[change_copy(&change)])
        .unwrap());
    let current = disk.store.load().unwrap().unwrap();
    let hostiles = after
        .actors()
        .iter()
        .filter(|a| a.role == world_core::area::Role::Hostile)
        .count();
    let expected: u32 = if hostiles > world_core::area::LEGACY_ACTORS {
        137
    } else {
        136
    };
    assert_eq!(current.encode().unwrap()[8..12], expected.to_le_bytes());
    let record = current.record(before.binding().scene).unwrap();
    assert_eq!(record.area_identity, after.identity());
    assert_eq!(
        record.warp_book,
        old.record(before.binding().scene).unwrap().warp_book
    );
    assert!(record.warp_book.used());
}

/// re772: a record of a population above the inline 128 rows is a save155
/// (the actor extension record AXT1 after the save154 tail) inside a
/// journal137; it decodes to the same record, re-encodes byte for byte,
/// keeps every row's timer and pose, and its tampered or truncated forms
/// are refused. A record of a smaller population keeps its older version.
#[test]
fn a_population_above_the_inline_bound_is_a_save155_in_a_journal137() {
    let (before, after, _collision) = fixture();
    let hostiles = after.actors().len();
    assert!(hostiles > world_core::area::LEGACY_ACTORS, "{hostiles}");
    let mut snapshot = saved(&after);
    // A timer and a pose beyond the inline rows survive the round trip.
    let last = snapshot.area_combat.ids().last().unwrap();
    let count = snapshot.area_combat.ids().count();
    let mut overflow = snapshot.area_combat.encode_overflow();
    let row = (count - 1 - world_core::area::LEGACY_ACTORS) * 8;
    overflow[row + 4..row + 8].copy_from_slice(&100u32.to_le_bytes());
    snapshot.area_combat = world_core::area_combat::Population::decode_extended(
        &snapshot.area_combat.encode(),
        Some(&overflow),
    )
    .unwrap();
    snapshot.area_motion =
        world_core::area_motion::Motion::from_population(&after, &snapshot.area_combat, None);
    snapshot.validate().unwrap();
    assert!(snapshot.actors_extended());
    let bytes = snapshot.encode();
    assert_eq!(
        bytes[8..12],
        crate::save::ACTOR_EXTENSION_SAVE_VERSION.to_le_bytes()
    );
    let decoded = Snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded, snapshot);
    assert_eq!(decoded.encode(), bytes);
    assert!(decoded.area_combat.remaining(last).unwrap() > 0);
    // Every single-byte change of the extension record is refused.
    let axt = bytes.len() - 8 - 4 - world_core::actor_extension::RECORD_SIZE;
    for at in [axt, axt + 8, axt + 16, axt + 16 + 4] {
        let mut bad = bytes.clone();
        bad[at] ^= 1;
        let end = bad.len() - 8;
        let check = crate::save::fingerprint(&bad[..end]);
        bad[end..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&bad).is_err(), "byte {at}");
    }
    // The body alone (as a save154 without its extension) is refused.
    let mut short = bytes[..axt].to_vec();
    short[8..12].copy_from_slice(&crate::save::WARP_NETWORK_SAVE_VERSION.to_le_bytes());
    short.extend_from_slice(&0u32.to_le_bytes());
    let check = crate::save::fingerprint(&short);
    short.extend_from_slice(&check.to_le_bytes());
    assert!(Snapshot::decode(&short).is_err());
    // The journal carrying it is a journal137 and round-trips.
    let profile = Profile::new("FieldSpawnBound".into()).unwrap();
    let journal = Journal::new(&profile, snapshot.clone())
        .unwrap()
        .first_commit();
    let encoded = journal.encode().unwrap();
    assert_eq!(encoded[8..12], 137u32.to_le_bytes());
    let back = Journal::decode(&encoded).unwrap();
    assert_eq!(back.encode().unwrap(), encoded);
    assert_eq!(back.record(after.binding().scene).unwrap(), &snapshot);
    // The predecessor's smaller population keeps its own version.
    let small = saved(&before);
    assert!(!small.actors_extended());
    assert_ne!(
        small.encode()[8..12],
        crate::save::ACTOR_EXTENSION_SAVE_VERSION.to_le_bytes()
    );
}
