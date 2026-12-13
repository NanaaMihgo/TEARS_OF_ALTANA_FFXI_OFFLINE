//! Portable memory ownership only. The Host fixture's typed prior Bard50,
//! primitive/physical training and owned scroll are analytical prerequisites;
//! learning, payment, pending cast, save and cold Continue are actual commands.
use crate::{
    identity::CharacterEntry,
    journal::{Journal, Store},
    save::{Camera, SaveStore, Snapshot},
    Host,
};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use world_core::{
    authority::{BardTarget, Command, Request},
    bard_catalog::SongId,
    bard_music::Source,
};

struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "ffxi-portable-host-{}-{stamp}-{}",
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
fn camera() -> Camera {
    Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn files(path: &std::path::Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut rows: Vec<_> = fs::read_dir(path)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (PathBuf::from(e.file_name()), crate::snapshot_read(e.path()))
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows
}
fn fresh(path: &std::path::Path) -> (CharacterEntry, Host) {
    let e = CharacterEntry::load(path);
    let h = Host::new(
        super::bard_record_tests::authority(true, true),
        e.gate(),
        SaveStore::new(path, 42),
    );
    (e, h)
}
fn command(h: &mut Host, c: Command) -> bool {
    h.receive(
        &Request {
            sequence: h.next_sequence(),
            command: c,
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}
#[test]
fn portable_snapshot_clone_detaches_and_preserves_legacy_imports_and_records() {
    let original = crate::save::tests::sample();
    let sibling = original.clone();
    assert!(std::ptr::eq(original.data(), sibling.data()));
    let bytes = original.encode();
    let mut candidate = sibling.clone();
    candidate.position[0] += 1.;
    assert!(!std::ptr::eq(original.data(), candidate.data()));
    assert!(std::ptr::eq(original.data(), sibling.data()));
    assert_eq!(original.encode(), bytes);
    assert_eq!(sibling, original);
    assert_ne!(candidate, original);
    candidate.validate().unwrap();
    // Versions1–10 have import-only prefix layouts. Preserve their actual
    // extents and checksum rather than relabeling the modern256-byte writer.
    for (version, prefix) in [
        (1u32, 52),
        (2, 56),
        (3, 64),
        (4, 128),
        (5, 136),
        (6, 168),
        (7, 184),
        (8, 200),
        (9, 208),
        (10, 216),
    ] {
        let mut legacy = bytes[..prefix].to_vec();
        legacy[8..12].copy_from_slice(&version.to_le_bytes());
        legacy.extend(crate::save::fingerprint(&legacy).to_le_bytes());
        let imported = Snapshot::decode(&legacy).unwrap();
        let retained = imported.clone();
        let mut changed = imported.clone();
        changed.position[0] += 1.;
        assert_eq!(imported, retained, "legacy save{version}");
        assert_ne!(changed, retained, "legacy save{version}");
        assert_eq!(
            Snapshot::decode(&imported.encode()).unwrap(),
            imported,
            "canonical import save{version}"
        );
        assert_eq!(original.encode(), bytes);
    }
    // Save81's import-only LBD1 grammar assumes its earned controller is
    // adopted. Reuse the existing qualified predecessor fixture, rather than
    // relabeling an unadopted LBD2 record as an older active controller.
    let (expected, current, legacy) =
        crate::save::lightbringer_save_tests::legacy_lightbringer_sample();
    let imported = Snapshot::decode(&legacy).unwrap();
    assert_eq!(imported, expected);
    let mut changed = imported.clone();
    changed.position[0] += 1.;
    assert_eq!(imported, expected);
    assert_ne!(changed, expected);
    assert_eq!(imported.encode(), current);
    assert_eq!(Snapshot::decode(&current).unwrap(), imported);
    // The base fixture represents these writers. Later conditional formats
    // require their actual adopted contexts, covered by the paid Host proof
    // below and the existing per-extension compatibility regression.
    for version in 11..=80 {
        let before = original.encode_extended(version);
        let roundtrip = Snapshot::decode(&before).unwrap();
        assert_eq!(roundtrip.encode_extended(version), before, "save{version}");
        assert_eq!(original.encode(), bytes);
    }
    let cp = crate::checkpoint_ref(&original);
    let mut fork = cp.clone();
    assert!(std::ptr::eq(cp.data(), fork.data()));
    fork.position.x += 1.;
    assert!(!std::ptr::eq(cp.data(), fork.data()));
    assert_eq!(cp.position.x, original.position[0]);
    assert_eq!(fork.position.x, candidate.position[0]);
}
#[test]
fn portable_actual_host_paid_candidate_refusal_isolated_from_disk_and_cold_continue() {
    let root = Temporary::new();
    let song = SongId::new(378).unwrap();
    let mut e = CharacterEntry::load(&root.0);
    e.create("PortableCold".into()).unwrap();
    let profile = e.view().profile.as_ref().unwrap().clone();
    let mut prior = super::bard_record_tests::bard_with_physical(true);
    assert!(prior
        .inventory
        .add(world_core::bard_items::scroll(song).unwrap(), 1));
    prior.validate().unwrap();
    let initial = prior.clone();
    let journal = Journal::new(&profile, prior).unwrap().first_commit();
    Store::new(&root.0, &profile)
        .unwrap()
        .commit(None, &journal)
        .unwrap();
    drop(e);
    let (mut e, mut h) = fresh(&root.0);
    h.continue_character(&mut e).unwrap();
    assert!(command(&mut h, Command::LearnBardSong(song)));
    assert!(command(
        &mut h,
        Command::CastBardSong {
            song,
            target: BardTarget::Party
        }
    ));
    for _ in 0..17 {
        h.advance(1. / 60.).unwrap();
    }
    let expected = h.checkpoint();
    let pending = expected.bard_runtime.pending(Source::Player).unwrap();
    assert_eq!(pending.remaining, pending.quote.casting - 17);
    assert_eq!(
        expected.bard_runtime.song_recast(Source::Player, song),
        pending.quote.recast - 17
    );
    h.save(&SaveStore::new(&root.0, 42), camera()).unwrap();
    let disk = files(&root.0);
    let witness = expected.clone();
    let mut rejected = expected.clone();
    assert!(std::ptr::eq(expected.data(), rejected.data()));
    rejected.position.x = f32::NAN;
    assert!(!std::ptr::eq(expected.data(), rejected.data()));
    assert!(h.restore(rejected).is_err());
    assert_eq!(expected, witness);
    assert_eq!(h.checkpoint(), expected);
    assert_eq!(files(&root.0), disk);
    assert!(
        !initial.bard_knowledge.knows(song),
        "owned prior snapshot must retain its pre-command knowledge"
    );
    assert!(initial.bard_runtime.pending(Source::Player).is_none());
    drop(h);
    drop(e);
    let (mut e, mut h) = fresh(&root.0);
    h.continue_character(&mut e).unwrap();
    assert_eq!(h.checkpoint(), expected);
    assert_eq!(files(&root.0), disk);
    for _ in 0..pending.remaining {
        h.advance(1. / 60.).unwrap();
    }
    assert!(h.state().bard_runtime.pending(Source::Player).is_none());
    assert_eq!(
        h.state().bard_runtime.song_recast(Source::Player, song),
        pending.quote.recast - pending.quote.casting
    );
    assert!(
        expected.bard_runtime.pending(Source::Player).is_some(),
        "advancing restored authority cannot mutate retained checkpoint handle"
    );
    assert!(world_core::job_access::enabled(world_core::jobs::Job::Bard));
}
