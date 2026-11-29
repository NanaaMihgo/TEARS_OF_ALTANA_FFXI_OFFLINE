//! Carry and explicit temporary refusal only. No mixed runtime/envelope or
//! earned acquisition is claimed by these standalone typed history fixtures.
use crate::save::{self, Snapshot};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub(crate) struct Temporary(pub(crate) PathBuf);
impl Temporary {
    pub(crate) fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "ffxi-mixed-carry-{}-{stamp}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub(crate) fn files(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut rows: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (PathBuf::from(e.file_name()), fs::read(e.path()).unwrap())
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows
}
pub(crate) fn history() -> world_core::mixed_native::Extensions {
    use world_core::{
        jobs::{Career, Job},
        native_tp::{Context, Legacy},
    };
    let career =
        Career::start_campaign_encounters(Job::Warrior, world_core::campaign::Campaign::SanDoria)
            .unwrap();
    let mut mixed = world_core::mixed_native::Extensions::default();
    assert!(mixed
        .tp
        .adopt_checked(
            Context {
                world: (7, 9),
                owners: &[]
            },
            Legacy {
                career,
                samurai: &Default::default(),
                dark_magic: &Default::default()
            }
        )
        .unwrap());
    assert!(mixed.used() && mixed.tp.is_empty());
    mixed
}
fn camera(s: &Snapshot) -> save::Camera {
    save::Camera {
        yaw: s.yaw,
        pitch: s.pitch,
        distance: s.distance,
    }
}

#[test]
fn mixed_host_state_checkpoint_snapshot_carry_and_nested_cow_preserve_complete_bundles() {
    let authority = crate::bard_record_tests::authority(false, false);
    let mut state = authority.state().clone();
    state.mixed = history();
    let original = state.mixed.clone();
    let snapshot = crate::snapshot(
        &state,
        42,
        save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        },
    );
    assert_eq!(snapshot.mixed, original);
    let checkpoint = crate::checkpoint_ref(&snapshot);
    assert_eq!(checkpoint.mixed, original);
    let back = crate::snapshot_checkpoint(&checkpoint, snapshot.zone, camera(&snapshot));
    assert_eq!(back, snapshot);
    let mut fork = back.clone();
    assert!(std::ptr::eq(fork.data(), back.data()));
    fork.mixed.tp.depart();
    assert!(!std::ptr::eq(fork.data(), back.data()));
    assert_eq!(back.mixed, original);
    assert_eq!(checkpoint.mixed, original);
    assert_eq!(state.mixed, original);
    assert_eq!(fork.mixed.tp.world(), None);
    assert_eq!(back.mixed.tp.world(), Some((7, 9)));
    assert!(
        fork.mixed.used(),
        "empty live rows retain the temporary refusal"
    );
    // History bound to another world (7, 9) cannot authenticate its
    // save145 envelope against this record's actual scene/population, while
    // departed (world-released) history is portable.
    assert!(snapshot.validate().is_err());
    fork.validate().unwrap();
}

#[test]
fn mixed_used_history_pose_write_refuses_before_any_file_mutation_and_predecessors_stay_exact() {
    let root = Temporary::new();
    let original = save::tests::sample();
    let store = save::SaveStore::new(&root.0, original.zone);
    store.write(original.clone()).unwrap();
    let bytes = fs::read(&store.path).unwrap();
    let backup = store.path.with_extension("verified-before-mixed.bak");
    fs::write(&backup, &bytes).unwrap();
    let before = files(&root.0);
    let mut used = original.clone();
    used.mixed = history();
    let value = used.clone();
    assert!(store.write(used.clone()).is_err());
    assert_eq!(used, value);
    assert_eq!(files(&root.0), before);
    let missing = root.0.join("must-not-create");
    let absent = save::SaveStore::new(&missing, used.zone);
    assert!(absent.write(used.clone()).is_err());
    assert!(!missing.exists());
    assert_eq!(fs::read(&backup).unwrap(), bytes);
    // This unadopted fixture represents these predecessor writers. Import-only
    // prefixes and later conditional formats retain their qualified fixtures
    // in portable_state_tests and the individual extension regressions.
    for version in 11..=80 {
        let old = original.encode_extended(version);
        let decoded = Snapshot::decode(&old).unwrap();
        assert!(!decoded.mixed.used());
        assert_eq!(decoded.encode_extended(version), old);
    }
    assert_eq!(Snapshot::decode(&bytes).unwrap(), original);
}

/// History bound to this snapshot's actual world, as the runtime binds it.
pub(crate) fn bound_history(s: &Snapshot) -> world_core::mixed_native::Extensions {
    use world_core::native_tp::{Context, Legacy};
    let mut mixed = world_core::mixed_native::Extensions::default();
    assert!(mixed
        .tp
        .adopt_checked(
            Context {
                world: (s.zone, s.area_identity),
                owners: &[]
            },
            Legacy {
                career: s.career,
                samurai: &s.samurai,
                dark_magic: &s.dark_magic,
            }
        )
        .unwrap());
    mixed
}

/// An actual area-bound snapshot; native TP needs a real scene/population.
pub(crate) fn area_sample() -> Snapshot {
    area_sample_at(42)
}
pub(crate) fn area_sample_at(scene: u64) -> Snapshot {
    let authority = crate::ambient_record_tests::authority(scene, true);
    let s = crate::snapshot(
        authority.state(),
        scene,
        save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        },
    );
    assert_ne!(s.area_identity, 0);
    s
}

#[test]
fn mixed_save145_round_trips_used_history_and_keeps_predecessors_exact() {
    let original = area_sample();
    let predecessor = original.encode();
    let mut used = original.clone();
    used.mixed = bound_history(&used);
    assert!(used.mixed.used());
    let bytes = used.encode_mixed_save().unwrap();
    assert_eq!(&bytes[8..12], &145u32.to_le_bytes());
    let decoded = Snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded, used);
    assert_eq!(decoded.encode_mixed_save().unwrap(), bytes);
    // Unused history never selects save145; predecessors stay byte-exact.
    assert!(original.encode_mixed_save().is_err());
    assert_eq!(original.encode(), predecessor);
    assert_eq!(Snapshot::decode(&predecessor).unwrap(), original);
    // Authenticated used history is now an ordinary durable record.
    decoded.validate().unwrap();
}

#[test]
fn mixed_save145_refuses_corrupt_truncated_and_foreign_input() {
    let mut used = area_sample();
    used.mixed = bound_history(&used);
    let bytes = used.encode_mixed_save().unwrap();
    let reseal = |b: &mut Vec<u8>| {
        let end = b.len() - 8;
        let check = crate::save::fingerprint(&b[..end]);
        b[end..].copy_from_slice(&check.to_le_bytes());
    };
    let mut cases: Vec<Vec<u8>> = Vec::new();
    let mut b = bytes.clone();
    b[20] ^= 1; // unsealed body corruption
    cases.push(b);
    cases.push(bytes[..bytes.len() - 1].to_vec()); // truncation
    let mut b = bytes.clone();
    let at = save::AMBIENT_SIZE - 8;
    b[at] = b[at].wrapping_add(1); // envelope length, resealed
    reseal(&mut b);
    cases.push(b);
    let mut b = bytes.clone();
    let at = save::AMBIENT_SIZE - 8 + 4; // envelope magic, resealed
    b[at] ^= 1;
    reseal(&mut b);
    cases.push(b);
    for case in cases {
        assert!(Snapshot::decode(&case).is_err());
    }
    // A save145 for another zone cannot authenticate its world-bound TP.
    let mut foreign = used.clone();
    foreign.zone ^= 1;
    assert!(foreign.encode_mixed_save().is_err());
}
