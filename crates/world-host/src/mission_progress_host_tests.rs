//! re835: WotG missions 8-14 and Seekers of Adoulin missions 1-6 to 2-2
//! with Flavors of Our Lives through the host: the progress past what
//! WTG1/SOA1 hold rides in the `.missions` sidecar beside the journal, the
//! records keep v116's values (WotG mission 8, SoA 1-6), a missing sidecar
//! leaves them as saved.
use super::*;
use crate::identity::{Appearance, CharacterEntry};
use glam::{Vec2, Vec3};
use std::{fs, sync::Arc};
use world_core::{
    area::{Binding, Definition},
    authority::{Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
    soa, warp_network as wn, wotg,
};

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn floors(centres: &[Vec3]) -> CollisionWorld {
    CollisionWorld::new(centres.iter().flat_map(|c| {
        let (x, y, z, r) = (c.x, c.y, c.z, 6.);
        [
            [[x - r, y, z - r], [x + r, y, z + r], [x + r, y, z - r]],
            [[x - r, y, z - r], [x - r, y, z + r], [x + r, y, z + r]],
        ]
    }))
}
fn area(zone: u16, centres: &[Vec3]) -> Authority {
    let scene = wn::scene(zone).unwrap();
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: zone,
                entity_slot: if zone >= 256 {
                    86235 + u32::from(zone)
                } else {
                    6720 + u32::from(zone)
                },
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            centres[0],
        )
        .unwrap(),
    );
    Authority::new_area(floors(centres), Vec2::ZERO, scene, definition).unwrap()
}
fn row(id: u32) -> Vec3 {
    let r = world_core::lsb_npcs::row(id).unwrap();
    Vec3::new(r.position.x, r.position.y, r.position.z)
}
fn western_adoulin() -> Authority {
    area(
        256,
        &[
            row(soa::BRENTON),
            row(soa::BERGHENT),
            row(soa::MASAD),
            row(soa::DEWALT),
        ],
    )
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
/// Interact with `id`, answer `option` (if an event played) and close:
/// the event it played.
fn talk(host: &mut Host, id: u32, option: i32) -> Option<u16> {
    let at = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == id)
        .expect("the actor stands in its area")
        .position;
    let mut cp = host.checkpoint();
    cp.position = at + Vec3::new(0.8, 0., 0.);
    host.restore(cp).unwrap();
    let before = host.state().maw_event.map(|(_, _, s, _)| s);
    send(host, Command::Interact);
    let played = host
        .state()
        .maw_event
        .filter(|(_, _, s, _)| Some(*s) != before);
    if let Some((zone, event, _, _)) = played {
        send(
            host,
            Command::EventAnswer {
                zone,
                event,
                played: true,
                option,
                frames: 0,
            },
        );
    }
    send(host, Command::CloseDialogue);
    played.map(|(_, e, _, _)| e)
}
/// The record bytes after `magic` in `bytes` (the last occurrence).
fn record<'a>(bytes: &'a [u8], magic: &[u8; 4]) -> &'a [u8] {
    let at = bytes
        .windows(4)
        .rposition(|w| w == magic)
        .expect("the record is in the file");
    &bytes[at..]
}
fn temp_root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-re835-{tag}-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        crate::test_dir_serial()
    ));
    fs::create_dir(&root).unwrap();
    root
}
/// `RE835_MISSIONS_FIXTURE`: a copy of the save folder (for the v116
/// upgrade tool's proof).
fn keep_fixture(root: &std::path::Path) {
    if let Some(keep) = std::env::var_os("RE835_MISSIONS_FIXTURE") {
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
fn flavors_and_later_missions_ride_beside_the_save_and_records_keep_v116_values() {
    let root = temp_root("missions");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Pioneer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    // Berghent and Dewalt have a presentation (a resident figure, or an
    // undrawn object where their look has no drawn body).
    for id in [soa::BERGHENT, soa::DEWALT] {
        assert!(
            world_core::session_actors::presentation_kind(host.state().area.as_deref(), id)
                .is_some(),
            "{id:08x}"
        );
    }
    // Flavors of Our Lives at Berghent: "No." (0) leaves it available and
    // 81 offers it again; "Yes." (1) accepts it.
    assert_eq!(talk(&mut host, soa::BERGHENT, 0), Some(soa::FLAVORS_OFFER));
    assert_eq!(host.state().soa.flavors(), (soa::AVAILABLE, 0));
    assert_eq!(
        talk(&mut host, soa::BERGHENT, soa::ACCEPTS),
        Some(soa::FLAVORS_OFFER_AGAIN)
    );
    assert_eq!(host.state().soa.flavors(), (soa::ACCEPTED, 0));
    assert_eq!(talk(&mut host, soa::DEWALT, 0), None);
    assert_eq!(talk(&mut host, soa::MASAD, 0), Some(soa::FLAVORS_MASAD));
    assert_eq!(talk(&mut host, soa::DEWALT, 0), Some(soa::FLAVORS_DEWALT));
    assert_eq!(host.state().soa.flavors(), (soa::ACCEPTED, 2));
    // Mission 1-6 still waits for its imprimatur gate.
    assert_eq!(talk(&mut host, soa::BRENTON, 0), None);
    // Past it (verification seed): Brenton's 4 and the Dinner Invitation.
    let flavors = host.state().soa;
    let mut cp = host.checkpoint();
    cp.soa = soa::Record::adoulin_seed(soa::LIFE_ON_THE_FRONTIER).unwrap();
    host.restore(cp).unwrap();
    assert_eq!(
        talk(&mut host, soa::BRENTON, 0),
        Some(soa::BRENTON_FRONTIER)
    );
    assert!(host.state().soa.dinner_invitation());
    let mut cp = host.checkpoint();
    cp.soa = flavors;
    host.restore(cp).unwrap();
    // WotG mission 10 (verification seed past mission 8's gate) at status
    // 6 and SoA mission 2-1-1 (past the imprimatur gates).
    let mut cp = host.checkpoint();
    cp.key_items
        .grant(world_core::key_items::KeyItem::PureWhiteFeather);
    cp.wotg = wotg::Progress::wings_seed(wotg::DAUGHTER_OF_A_KNIGHT, 6).unwrap();
    let mut soa_seed = soa::Record::adoulin_seed(soa::BUDDING_PROSPECTS).unwrap();
    assert!(soa_seed
        .masad(1000, &mut Vec::new())
        .is_some_and(|s| s.event == soa::MASAD_BUDDING));
    cp.soa = soa_seed;
    host.restore(cp).unwrap();
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    let side = crate::mission_progress::path(&path);
    let kept = crate::mission_progress::decode(&fs::read(&side).unwrap(), &bytes).unwrap();
    assert!(!kept.is_empty());
    assert!(kept.iter().all(|k| k.wotg.is_some() || k.soa.is_some()));
    // The records hold v116's values: WotG mission 8 at status 0, SoA 1-6.
    let w = record(&bytes, b"WTG1");
    assert_eq!((w[8], w[9]), (wotg::IN_THE_NAME_OF_THE_FATHER, 0));
    let s = record(&bytes, b"SOA1");
    assert_eq!((s[4], s[5]), (soa::LIFE_ON_THE_FRONTIER, 0));
    keep_fixture(&root);
    let (w, r) = (host.state().wotg, host.state().soa);
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().wotg, w);
    assert_eq!(host.state().soa, r);
    assert_eq!(
        host.state().soa.mission(),
        soa::THE_LIGHT_SHINING_IN_YOUR_EYES
    );
    drop(host);
    drop(entry);
    // Without the sidecar: the records as saved.
    fs::remove_file(&side).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store);
    host.continue_character(&mut entry).unwrap();
    let keys = host.state().key_items;
    assert_eq!(
        host.state().wotg.mission(&keys),
        wotg::IN_THE_NAME_OF_THE_FATHER
    );
    assert_eq!(host.state().soa.mission(), soa::LIFE_ON_THE_FRONTIER);
    assert_eq!(host.state().soa.flavors(), (soa::AVAILABLE, 0));
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}
