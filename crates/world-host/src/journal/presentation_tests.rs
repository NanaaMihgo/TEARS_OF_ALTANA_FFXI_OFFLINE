use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
static TEMP: AtomicU64 = AtomicU64::new(0);
fn profile() -> Profile {
    Profile::new("WeatherStorage".into()).unwrap()
}

#[test]
fn weather_presentation_journal_keeps_one_active_capsule_and_legacy_bytes() {
    let snapshot = crate::save::tests::sample();
    let profile = profile();
    let ordinary = Journal::new(&profile, snapshot.clone()).unwrap();
    let legacy = ordinary.encode().unwrap();
    assert_eq!(Journal::decode(&legacy).unwrap(), ordinary);
    let held = ordinary.clone().with_presentation(vec![1, 2, 3]).unwrap();
    let bytes = held.encode().unwrap();
    assert_eq!(
        &bytes[8..12],
        &crate::presentation::JOURNAL_VERSION.to_le_bytes()
    );
    let (inner, _) = crate::presentation::unwrap(
        &bytes,
        MAGIC,
        crate::presentation::JOURNAL_VERSION,
        MIXED_MAX_BYTES,
    )
    .unwrap();
    assert_eq!(inner, legacy);
    let restored = Journal::decode(&bytes).unwrap();
    assert_eq!(restored, held);
    assert_eq!(restored.active_presentation().unwrap().payload(), [1, 2, 3]);
    let next = restored.checkpoint(snapshot.clone()).unwrap();
    assert!(
        next.active_presentation().is_none(),
        "a new gameplay checkpoint cannot retain an old capsule"
    );
    let bound = next.with_presentation(vec![4, 5]).unwrap();
    assert_eq!(bound.active_presentation().unwrap().revision(), 2);
    let first = bound.clone().first_commit();
    assert_eq!(first.active_presentation().unwrap().revision(), 1);
    first.validate().unwrap();
    let mut destination = snapshot.clone();
    destination.zone = 43;
    let travelled = held.travel(snapshot.clone(), destination).unwrap();
    assert_eq!(travelled.records.len(), 2);
    assert!(travelled.active_presentation().is_none());
    assert_eq!(travelled.active().zone, 43);
    assert_eq!(
        Journal::decode(&travelled.encode().unwrap()).unwrap(),
        travelled
    );
}

#[test]
fn weather_presentation_journal_disk_conflict_and_wrapper_failure_are_atomic() {
    let profile = profile();
    let snapshot = crate::save::tests::sample();
    let root = std::env::temp_dir().join(format!(
        "ffxi-presentation-journal-{}-{}",
        std::process::id(),
        TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    let store = Store::new(&root, &profile).unwrap();
    let first = Journal::new(&profile, snapshot.clone())
        .unwrap()
        .with_presentation(vec![7])
        .unwrap();
    store.commit(None, &first).unwrap();
    assert_eq!(store.load().unwrap(), Some(first.clone()));
    let bytes = fs::read(store.path()).unwrap();
    let mut bad = bytes.clone();
    bad[24] ^= 128;
    assert!(Journal::decode(&bad).is_err());
    let nested = crate::presentation::wrap(
        MAGIC,
        crate::presentation::JOURNAL_VERSION,
        &bytes,
        &first.active_presentation().unwrap().encode(),
    );
    assert!(Journal::decode(&nested).is_err());
    let second = first
        .checkpoint(snapshot.clone())
        .unwrap()
        .with_presentation(vec![8])
        .unwrap();
    assert!(store.commit(Some(0), &second).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), bytes);
    store.commit(Some(1), &second).unwrap();
    let durable = fs::read(store.path()).unwrap();
    assert_eq!(store.load().unwrap(), Some(second));
    assert!(store.commit(Some(1), &first).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), durable);
    fs::remove_dir_all(root).unwrap();
}
