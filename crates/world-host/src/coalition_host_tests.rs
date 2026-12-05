//! re839: Coalition Assignments (engine-authored) through the host: a
//! pioneer's first visit to a Task Delegator, an assignment undertaken from
//! its menu and reported with its delivery, the bayld, fame and imprimaturs
//! spent; the desk beside the save in `.coalition` (the spent count and the
//! fame in `.missions`); the tenth assignment opens mission 1-6 at Brenton.
use super::*;
use crate::identity::{Appearance, CharacterEntry};
use glam::{Vec2, Vec3};
use std::{fs, sync::Arc};
use world_core::{
    area::{Binding, Definition},
    authority::{Command, Request},
    campaign::Campaign,
    coalition::{self as co, Coalition},
    collision::CollisionWorld,
    inventory::Item,
    jobs::Job,
    soa, warp_network as wn,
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
fn row(id: u32) -> Vec3 {
    world_core::lsb_npcs::row(id).unwrap().position
}
fn western_adoulin() -> Authority {
    // Brenton stands 1.8 m from the Pioneers' Task Delegator: one floor.
    let centres = [row(soa::BRENTON)];
    let scene = wn::scene(256).unwrap();
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: 256,
                entity_slot: 86235 + 256,
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            centres[0] + Vec3::new(3., 0., 3.),
        )
        .unwrap(),
    );
    Authority::new_area(floors(&centres), Vec2::ZERO, scene, definition).unwrap()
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
fn stand_by(host: &mut Host, id: u32) {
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
}
/// Speak to the Pioneers' Task Delegator, take the menu rows `codes` and
/// close: whether each was taken.
fn desk(host: &mut Host, codes: &[u8]) -> Vec<bool> {
    let id = Coalition::Pioneers.delegator();
    stand_by(host, id);
    send(host, Command::Interact);
    assert_eq!(host.state().conversation.npc_id(), Some(id));
    let menu = host.state().warp_menu().expect("the desk's menu");
    assert!(menu
        .title
        .starts_with("Pioneers' Coalition | Task Delegator | "));
    let taken = codes
        .iter()
        .map(|c| send(host, Command::Warp(wn::Choice::Coalition(*c))))
        .collect();
    send(host, Command::CloseDialogue);
    taken
}
fn temp_root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-re839-{tag}-{}-{}-{}",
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
/// `RE839_COALITION_FIXTURE`: a copy of the save folder (for the v117
/// upgrade tool's proof).
fn keep_fixture(root: &std::path::Path) {
    if let Some(keep) = std::env::var_os("RE839_COALITION_FIXTURE") {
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
fn a_coalition_assignment_is_taken_reported_kept_beside_the_save_and_opens_mission_one_six() {
    world_core::owned_text::numbered();
    let root = temp_root("coalition");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Pioneer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    // Not yet a registered pioneer: the desk explains, no menu.
    let mut cp = host.checkpoint();
    cp.soa = soa::Record::verification_seed(soa::PIONEER_REGISTRATION).unwrap();
    host.restore(cp).unwrap();
    let id = Coalition::Pioneers.delegator();
    assert!(
        world_core::session_actors::presentation_kind(host.state().area.as_deref(), id).is_some()
    );
    stand_by(&mut host, id);
    send(&mut host, Command::Interact);
    assert!(host.state().warp_menu().is_none());
    let pages = &host.state().npcs.iter().find(|n| n.id == id).unwrap().pages;
    assert_eq!(pages[1], "[256:7306] [256:7307]", "{pages:?}");
    send(&mut host, Command::CloseDialogue);
    // Brenton registers the pioneer (mission 1-5): the badge.
    stand_by(&mut host, soa::BRENTON);
    send(&mut host, Command::Interact);
    send(&mut host, Command::CloseDialogue);
    assert_eq!(host.state().soa.mission(), soa::LIFE_ON_THE_FRONTIER);
    // The first visit gives ten imprimaturs; undertake the Pioneers'
    // procurement in Ceizak Battlegrounds (two Dryad Roots), whose report
    // waits for them.
    assert_eq!(desk(&mut host, &[1, co::REPORT]), vec![true, false]);
    let pages = &host.state().npcs.iter().find(|n| n.id == id).unwrap().pages;
    assert!(
        pages[0].starts_with("[256:7354#3] [256:7356/0 3] [Bring back"),
        "{pages:?}"
    );
    assert_eq!(host.state().soa.desk().stock, co::STOCK_MAX - 1);
    assert_eq!(host.state().soa.desk().held, 1);
    // Another Pioneers' assignment waits while one is held.
    assert_eq!(desk(&mut host, &[2]), vec![false]);
    let mut cp = host.checkpoint();
    assert!(cp.inventory.add(Item::DryadRoot, 2));
    host.restore(cp).unwrap();
    assert_eq!(desk(&mut host, &[co::REPORT]), vec![true]);
    let r = host.state().soa;
    assert_eq!(host.state().inventory.count(Item::DryadRoot), 0);
    assert_eq!(r.desk().held, 0);
    assert_eq!(r.desk().stock, co::STOCK_MAX);
    assert_eq!(r.imprimaturs_spent(), 1);
    assert_eq!(r.bayld(), soa::REGISTRATION_BAYLD + co::BAYLD);
    // A held assignment rides in `.coalition`, the spent count and fame in
    // `.missions`; SOA1 keeps 1-6 and the bayld.
    assert_eq!(desk(&mut host, &[2]), vec![true]);
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    let desk_side = crate::coalition_desk::path(&path);
    let kept = crate::coalition_desk::decode(&fs::read(&desk_side).unwrap(), &bytes).unwrap();
    assert_eq!(kept.len(), 1);
    let missions = crate::mission_progress::decode(
        &fs::read(crate::mission_progress::path(&path)).unwrap(),
        &bytes,
    )
    .unwrap();
    assert!(missions.iter().any(|k| k.soa.is_some()));
    keep_fixture(&root);
    let r = host.state().soa;
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().soa, r);
    assert_eq!(host.state().soa.desk().held, 2);
    drop(host);
    drop(entry);
    // Without the desk sidecar: a fresh desk, the spent count kept.
    fs::remove_file(&desk_side).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store);
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().soa.desk(), co::Desk::default());
    assert_eq!(host.state().soa.imprimaturs_spent(), 1);
    // Nine done before (verification seed): the tenth opens mission 1-6 at
    // Brenton (4 and the Dinner Invitation).
    let mut cp = host.checkpoint();
    cp.soa = soa::Record::coalition_seed(9).unwrap();
    assert!(cp.inventory.add(Item::DryadRoot, 2));
    host.restore(cp).unwrap();
    stand_by(&mut host, soa::BRENTON);
    send(&mut host, Command::Interact);
    send(&mut host, Command::CloseDialogue);
    assert_eq!(host.state().soa.mission(), soa::LIFE_ON_THE_FRONTIER);
    assert_eq!(desk(&mut host, &[1, co::REPORT]), vec![true, true]);
    assert!(host.state().soa.imprimatur_gate(soa::FRONTIER_GATE));
    stand_by(&mut host, soa::BRENTON);
    send(&mut host, Command::Interact);
    assert_eq!(
        host.state().maw_event.map(|(_, e, _, _)| e),
        Some(soa::BRENTON_FRONTIER)
    );
    assert!(host.state().soa.dinner_invitation());
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// re839: Batallia Downs [S]'s Underpass Hatch leads into Everbloom Hollow
/// with the Pure White Feather (a warp request to its entry), and stays
/// sealed without it.
#[test]
fn the_underpass_hatch_carries_a_feather_holder_into_everbloom_hollow() {
    use world_core::gate_passages as gp;
    let hatch = gp::passage(gp::BATALLIA_DOWNS_S, gp::UNDERPASS_HATCH).unwrap();
    let at = Vec3::new(hatch.at[0], -hatch.at[1], hatch.at[2]);
    let scene = wn::scene(gp::BATALLIA_DOWNS_S).unwrap();
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: gp::BATALLIA_DOWNS_S,
                entity_slot: 6720 + u32::from(gp::BATALLIA_DOWNS_S),
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            at + Vec3::new(3., 0., 3.),
        )
        .unwrap(),
    );
    let authority = Authority::new_area(floors(&[at]), Vec2::ZERO, scene, definition).unwrap();
    let root = temp_root("hatch");
    let store = save::SaveStore::new(&root, scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(authority, entry.gate(), store);
    entry
        .enter_with_starting_job("Pioneer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    stand_by(&mut host, gp::UNDERPASS_HATCH);
    send(&mut host, Command::Interact);
    assert!(host.state().warp_request.is_none());
    let pages = &host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == gp::UNDERPASS_HATCH)
        .unwrap()
        .pages;
    assert_eq!(pages[0], gp::text::SEALED);
    send(&mut host, Command::CloseDialogue);
    let mut cp = host.checkpoint();
    cp.key_items
        .grant(world_core::key_items::KeyItem::PureWhiteFeather);
    host.restore(cp).unwrap();
    stand_by(&mut host, gp::UNDERPASS_HATCH);
    send(&mut host, Command::Interact);
    let request = host.state().warp_request.expect("the passage");
    assert_eq!(request.key.index, hatch.index);
    let d = wn::destination(request.key).unwrap();
    assert_eq!(d.arrival.zone, gp::EVERBLOOM_HOLLOW);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}
