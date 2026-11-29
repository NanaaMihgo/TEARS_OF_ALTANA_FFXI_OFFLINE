//! re878: fishing through the host's save: the main file and the older
//! sidecars (`.crafts` included) hold none of it (what v121-v126 and a
//! re876 build read is unchanged), `.fishing` keeps the gear and the
//! creel, `.crafts` the Fishing skill, Continue gives both back, a stale
//! sidecar still applies its one shared value and a damaged one is
//! ignored.
use super::*;
use crate::identity::{Appearance, CharacterEntry};
use glam::{Vec2, Vec3};
use std::{fs, sync::Arc};
use world_core::{
    area::{Binding, Definition},
    campaign::Campaign,
    collision::CollisionWorld,
    crafting::{self, Craft},
    fishing::Record,
    jobs::Job,
    warp_network as wn,
};

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn northern_sandoria() -> Authority {
    let scene = wn::scene(231).unwrap();
    let floor = CollisionWorld::new([
        [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
        [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
    ]);
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: 231,
                entity_slot: 86235 + 231,
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            Vec3::new(1., 0., 1.),
        )
        .unwrap(),
    );
    Authority::new_area(floor, Vec2::ZERO, scene, definition).unwrap()
}
fn temp_root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-re878-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    root
}
/// `RE878_FISHING_FIXTURE`: a copy of the save folder (for the v121-v126
/// tools' read-only proof).
fn keep_fixture(root: &std::path::Path) {
    if let Some(keep) = std::env::var_os("RE878_FISHING_FIXTURE") {
        let keep = std::path::PathBuf::from(keep);
        fs::create_dir_all(&keep).unwrap();
        for e in fs::read_dir(root).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                fs::copy(e.path(), keep.join(e.file_name())).unwrap();
            }
        }
    }
}

#[test]
fn fishing_rides_beside_the_save_and_older_readers_see_the_same_bytes() {
    let root = temp_root("fishing");
    let store = save::SaveStore::new(&root, wn::scene(231).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(northern_sandoria(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    // The save without fishing: what older builds write and read.
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let plain = fs::read(&path).unwrap();
    assert!(!crate::fishing::path(&path).exists());
    let extras_before = fs::read(crate::extras::path(&path)).ok();
    // Fishing 31.4 (Initiate, in `.crafts`), a Willow rod and Little
    // Worms in the crafting satchel, a Moat Carp caught; the gear, a
    // Rusty Bucket in the creel and the catch count in `.fishing`.
    let mut crafts = crafting::Record::default().with(Craft::Fishing, 314, 3);
    assert!(crafts.satchel.add(17391, 1));
    assert!(crafts.satchel.add(17396, 11));
    assert!(crafts.satchel.add(4401, 1));
    let mut fishing = Record {
        rod: 17391,
        bait: 17396,
        caught: 2,
        ..Default::default()
    };
    assert!(fishing.creel.add(90, 1));
    let mut cp = host.checkpoint();
    cp.crafts = crafts;
    cp.fishing = fishing;
    host.restore(cp).unwrap();
    host.save(&store, camera()).unwrap();
    let bytes = fs::read(&path).unwrap();
    // The main file holds no fishing: every record decodes with none.
    let journal = crate::journal::Journal::decode(&bytes).unwrap();
    for s in journal.snapshots() {
        assert!(s.fishing.is_default() && s.crafts.is_default());
    }
    assert_eq!(bytes.len(), plain.len());
    let extras_now = fs::read(crate::extras::path(&path)).ok();
    assert_eq!(extras_now.is_some(), extras_before.is_some());
    // `.crafts` keeps the skill and satchel as re876 wrote them (version
    // 1, known satchel items only); `.fishing` the rest.
    let (_, kept_crafts) =
        crate::crafts::decode(&fs::read(crate::crafts::path(&path)).unwrap(), &bytes).unwrap();
    assert!(kept_crafts
        .iter()
        .all(|(_, c)| c.encode() == crafts.encode()));
    let (exact, kept) =
        crate::fishing::decode(&fs::read(crate::fishing::path(&path)).unwrap(), &bytes).unwrap();
    assert!(exact);
    assert!(!kept.is_empty() && kept.iter().all(|(_, f)| *f == fishing));
    keep_fixture(&root);
    drop(host);
    drop(entry);
    // Continue: back.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(northern_sandoria(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().fishing, fishing);
    assert_eq!(host.state().crafts.skill(Craft::Fishing), 314);
    drop(host);
    drop(entry);
    // An older build rewrote the main file: the one shared value applies.
    let mut stale = fs::read(crate::fishing::path(&path)).unwrap();
    stale[20] ^= 1;
    let n = stale.len();
    let check = save::fingerprint(&stale[..n - 8]);
    stale[n - 8..].copy_from_slice(&check.to_le_bytes());
    fs::write(crate::fishing::path(&path), &stale).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(northern_sandoria(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().fishing, fishing);
    drop(host);
    drop(entry);
    // A damaged sidecar: ignored (crafting still applies), loading works.
    let mut bad = fs::read(crate::fishing::path(&path)).unwrap();
    bad[34] ^= 0x55;
    fs::write(crate::fishing::path(&path), &bad).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(northern_sandoria(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert!(host.state().fishing.is_default());
    assert_eq!(host.state().crafts.skill(Craft::Fishing), 314);
    // Saving without fishing removes the sidecar.
    host.save(&store, camera()).unwrap();
    assert!(!crate::fishing::path(&path).exists());
    let _ = fs::remove_dir_all(&root);
}
