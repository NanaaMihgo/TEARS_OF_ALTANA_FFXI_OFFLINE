//! re816: Seekers of Adoulin through the host: Darcia's 10117 and the
//! Geomagnetron, King Ranperre's Tomb's Geomagnetic Fount, Darcia's 10118,
//! Lower Jeuno's Waypoint (10120 and the passage into Ceizak Battlegrounds,
//! whose arrival plays 3), Western Adoulin's arrival 2, Brenton's 3 (bayld,
//! badge, map; mission 1-6 then waits), a Waypoint attuned and its warp
//! refused for kinetic units, then taken with units charged; Children of
//! the Rune at Octavien and the Yahse Wildflower to the Sowilo Claymore and
//! the Rune Fencer; Dances with Luopans to its homeland soil; Save/Continue
//! as save165 in journal147.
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
    soa,
    warp_network::{self as wn, Choice, Network},
};

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn scene(area: u16) -> u64 {
    wn::scene(area).unwrap()
}
/// Flat 12 m floors at `centres`.
fn floors(centres: &[Vec3]) -> CollisionWorld {
    CollisionWorld::new(centres.iter().flat_map(|c| {
        let (x, y, z, r) = (c.x, c.y, c.z, 6.);
        [
            [[x - r, y, z - r], [x + r, y, z + r], [x + r, y, z - r]],
            [[x - r, y, z - r], [x - r, y, z + r], [x + r, y, z + r]],
        ]
    }))
}
fn area(zone: u16, centres: &[Vec3], spawn: Vec3) -> Authority {
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: scene(zone),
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
            spawn,
        )
        .unwrap(),
    );
    Authority::new_area(floors(centres), Vec2::ZERO, scene(zone), definition).unwrap()
}
fn row(id: u32) -> Vec3 {
    let r = world_core::lsb_npcs::row(id).unwrap();
    Vec3::new(r.position.x, r.position.y, r.position.z)
}
fn lower_jeuno() -> Authority {
    let jeuno = soa::markers()
        .iter()
        .find(|m| m.kind == soa::Kind::JeunoWaypoint)
        .unwrap()
        .at;
    area(245, &[row(soa::DARCIA), jeuno], row(soa::DARCIA))
}
fn ranperre() -> Authority {
    let fount = soa::marker(190, 0x010b_e203).unwrap().at;
    area(190, &[fount], fount)
}
fn ceizak() -> Authority {
    let at = soa::onward_arrival().position;
    area(261, &[at], at)
}
fn western_adoulin() -> Authority {
    let platea = soa::waypoints().iter().find(|w| w.index == 1).unwrap();
    let pioneers = soa::waypoints().iter().find(|w| w.index == 2).unwrap();
    area(
        256,
        &[
            row(soa::BRENTON),
            row(soa::SYLVIE),
            platea.at,
            pioneers.at,
            pioneers.arrival.position,
        ],
        row(soa::BRENTON),
    )
}
fn eastern_adoulin() -> Authority {
    area(257, &[row(soa::OCTAVIEN)], row(soa::OCTAVIEN))
}
fn yahse() -> Authority {
    let flower = soa::markers()
        .iter()
        .find(|m| m.kind == soa::Kind::Wildflower)
        .unwrap()
        .at;
    area(260, &[flower], flower)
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
/// Interact with `id` and close: the event it played, if one.
fn talk(host: &mut Host, id: u32) -> Option<u16> {
    stand_by(host, id);
    let before = host.state().maw_event.map(|(_, _, s, _)| s);
    assert!(send(host, Command::Interact));
    let played = host
        .state()
        .maw_event
        .filter(|(_, _, s, _)| Some(*s) != before)
        .map(|(_, e, _, _)| e);
    assert!(send(host, Command::CloseDialogue));
    played
}
fn level(host: &mut Host, level: u8) {
    let mut cp = host.checkpoint();
    let rules = world_core::job_content::rules_for(cp.career).unwrap();
    let job = cp.career.main().unwrap();
    let xp = world_core::campaign::progression()
        .unwrap()
        .threshold(level)
        .unwrap()
        .saturating_sub(cp.career.xp_of(job));
    cp.career.award(xp, rules).unwrap();
    {
        let d = cp.data_mut();
        d.inventory.reconcile_loadout(d.career);
        d.party_battle.reconcile_level(d.career);
    }
    host.restore(cp).unwrap();
    assert_eq!(host.state().warp_level(), level);
}
fn zone(host: &Host) -> u16 {
    host.state().area.as_ref().unwrap().binding().area_ordinal
}

#[test]
fn the_retail_way_into_adoulin_its_first_missions_waypoints_and_the_rune_fencer() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-soa-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let store = |z| save::SaveStore::new(&root, scene(z));
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(lower_jeuno(), entry.gate(), store(245));
    entry
        .enter_with_starting_job("Pioneer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    assert!(!host.state().soa.used());
    // The Waypoint before mission 1-3: its page, no event, no warp.
    let jeuno = soa::markers()
        .iter()
        .find(|m| m.kind == soa::Kind::JeunoWaypoint)
        .unwrap()
        .id;
    assert_eq!(talk(&mut host, jeuno), None);
    assert!(host.state().warp_request.is_none());
    // Mission 1-1: Darcia's 10117 hands over the Geomagnetron.
    assert_eq!(talk(&mut host, soa::DARCIA), Some(soa::DARCIA_OFFER));
    assert_eq!(host.state().soa.mission(), soa::THE_GEOMAGNETRON);
    assert!(host.state().soa.has(soa::Key::Geomagnetron));
    // Mission 1-2: the fount of King Ranperre's Tomb, then Darcia's 10118.
    host.travel(ranperre(), store(190), camera()).unwrap();
    let fount = 0x010b_e203;
    assert_eq!(talk(&mut host, fount), None);
    assert!(host.state().soa.charged());
    let page = host.state().npcs.iter().find(|n| n.id == fount).unwrap();
    assert_eq!(page.pages, vec![soa::text::FOUNT_ATTUNED.to_owned()]);
    host.travel(lower_jeuno(), store(245), camera()).unwrap();
    assert_eq!(talk(&mut host, soa::DARCIA), Some(soa::DARCIA_PERMIT));
    assert_eq!(host.state().soa.mission(), soa::ONWARD_TO_ADOULIN);
    // Mission 1-3: the Waypoint's 10120 and the passage into Ceizak.
    assert_eq!(talk(&mut host, jeuno), Some(soa::JEUNO_WAYPOINT_EVENT));
    let request = host.state().warp_request.unwrap();
    assert_eq!(request.key.network, Network::Waypoint);
    assert_eq!(request.key.index, wn::ONWARD);
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_service(), Some(scene(261)));
    host.service_travel(ceizak(), store(261), camera()).unwrap();
    assert_eq!(zone(&host), 261);
    let s = host.state();
    assert_eq!(
        s.maw_event.map(|(z, e, _, _)| (z, e)),
        Some((261, soa::CEIZAK_ARRIVAL))
    );
    assert_eq!(s.soa.mission(), soa::HEARTWINGS_AND_THE_KINDHEARTED);
    // Mission 1-4: Western Adoulin's arrival; 1-5: Brenton.
    host.travel(western_adoulin(), store(256), camera())
        .unwrap();
    assert_eq!(
        host.state().maw_event.map(|(z, e, _, _)| (z, e)),
        Some((256, soa::ADOULIN_ARRIVAL))
    );
    assert_eq!(
        talk(&mut host, soa::BRENTON),
        Some(soa::BRENTON_REGISTRATION)
    );
    let s = host.state();
    assert_eq!(s.soa.mission(), soa::LIFE_ON_THE_FRONTIER);
    assert_eq!(s.soa.bayld(), soa::REGISTRATION_BAYLD);
    assert!(s.soa.has(soa::Key::PioneersBadge));
    // Mission 1-6 waits for its imprimatur gate: Brenton plays nothing new.
    assert_ne!(
        talk(&mut host, soa::BRENTON),
        Some(soa::BRENTON_REGISTRATION)
    );
    // Waypoints: Platea Triumphus attunes, Pioneer's Coalition attunes;
    // with no kinetic units the warp is refused.
    let platea = soa::waypoints().iter().find(|w| w.index == 1).unwrap();
    let pioneers = soa::waypoints().iter().find(|w| w.index == 2).unwrap();
    assert_eq!(talk(&mut host, pioneers.id), None);
    stand_by(&mut host, platea.id);
    assert!(send(&mut host, Command::Interact));
    assert!(host.state().soa.attuned(platea.unlock));
    let menu = host.state().warp_menu().unwrap();
    assert_eq!(menu.entries.len(), 1);
    let Choice::Go(key) = menu.entries[0].choice else {
        panic!("{menu:?}")
    };
    assert_eq!(
        (key.network, key.index),
        (Network::Waypoint, pioneers.unlock)
    );
    assert_eq!(
        menu.entries[0].blocker.as_deref(),
        Some(soa::text::INSUFFICIENT_UNITS)
    );
    assert!(!send(&mut host, Command::Warp(Choice::Go(key))));
    assert!(send(&mut host, Command::CloseDialogue));
    // re817: a Fire Crystal traded to the Waypoint charges 15 units; the
    // warp then costs 1.
    let crystal = world_core::inventory::Item::FireCrystal;
    let mut cp = host.checkpoint();
    assert!(cp.data_mut().inventory.add(crystal, 1));
    host.restore(cp).unwrap();
    assert!(send(&mut host, Command::Interact));
    let menu = host.state().warp_menu().unwrap();
    assert_eq!(menu.entries.len(), 2);
    assert_eq!(menu.entries[0].choice, Choice::Kinetic);
    assert_eq!(menu.entries[0].label, "Trade crystals | 15 kinetic units");
    assert_eq!(menu.entries[0].blocker, None);
    assert!(send(&mut host, Command::Warp(Choice::Kinetic)));
    assert_eq!(host.state().soa.kinetic(), 15);
    assert_eq!(host.state().inventory.count(crystal), 0);
    assert!(host.state().npcs.iter().any(|n| n.id == platea.id
        && n.pages
            == ["Your artifact has been charged with 15 kinetic units. Your current stock of kinetic units totals 15."]));
    assert!(!send(&mut host, Command::Warp(Choice::Kinetic)));
    let menu = host.state().warp_menu().unwrap();
    assert_eq!(menu.entries.len(), 1);
    assert_eq!(menu.entries[0].blocker, None);
    assert!(send(&mut host, Command::Warp(Choice::Go(key))));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_service(), Some(scene(256)));
    host.service_travel(western_adoulin(), store(256), camera())
        .unwrap();
    let s = host.state();
    assert_eq!(s.soa.kinetic(), 14);
    assert!(s.player.position.distance(pioneers.arrival.position) < 3.);
    // Children of the Rune: level 30, Octavien, the wildflower, Octavien.
    level(&mut host, 30);
    host.travel(eastern_adoulin(), store(257), camera())
        .unwrap();
    assert_eq!(talk(&mut host, soa::OCTAVIEN), Some(soa::RUNE_OFFER));
    assert_eq!(talk(&mut host, soa::OCTAVIEN), Some(soa::RUNE_REMINDER));
    host.travel(yahse(), store(260), camera()).unwrap();
    let flower = soa::markers()
        .iter()
        .find(|m| m.kind == soa::Kind::Wildflower)
        .unwrap()
        .id;
    assert_eq!(talk(&mut host, flower), None);
    assert!(host.state().soa.has(soa::Key::YahseWildflowerPetal));
    host.travel(eastern_adoulin(), store(257), camera())
        .unwrap();
    assert!(!host.state().career.job_unlocked(Job::RuneFencer));
    assert_eq!(talk(&mut host, soa::OCTAVIEN), Some(soa::RUNE_ENHANCEMENT));
    let s = host.state();
    assert!(s.career.job_unlocked(Job::RuneFencer));
    assert_eq!(
        s.inventory
            .count(world_core::inventory::Item::SowiloClaymore),
        1
    );
    assert_eq!(s.soa.rune(), soa::COMPLETED);
    assert!(s.soa.has(soa::Key::JobGestureRuneFencer));
    assert_eq!(talk(&mut host, soa::OCTAVIEN), Some(soa::RUNE_DONE));
    // Dances with Luopans: Sylvie accepts it; re817: with the Fistful of
    // Homeland Soil and a Petrified Log (a field drop) she takes the log for
    // the Luopan (34); after the Locus rest's warmth, 36 completes it.
    host.travel(western_adoulin(), store(256), camera())
        .unwrap();
    assert_eq!(talk(&mut host, soa::SYLVIE), Some(soa::LUOPANS_OFFER));
    assert_eq!(host.state().soa.luopans(), soa::ACCEPTED);
    assert_eq!(talk(&mut host, soa::SYLVIE), Some(soa::LUOPANS_REMINDER));
    let log = world_core::inventory::Item::PetrifiedLog;
    let mut cp = host.checkpoint();
    assert!(cp.data_mut().inventory.add(log, 1));
    host.restore(cp).unwrap();
    // Without the soil the log is not taken.
    assert_eq!(talk(&mut host, soa::SYLVIE), Some(soa::LUOPANS_REMINDER));
    assert_eq!(host.state().inventory.count(log), 1);
    let mut cp = host.checkpoint();
    let mut r = cp.soa;
    assert!(r.locus(
        soa::LA_THEINE_PLATEAU,
        wn::Nation::SanDoria,
        &mut Vec::new()
    ));
    cp.soa = r;
    host.restore(cp).unwrap();
    assert_eq!(talk(&mut host, soa::SYLVIE), Some(soa::LUOPANS_TRADE));
    assert_eq!(host.state().inventory.count(log), 0);
    assert!(host.state().soa.has(soa::Key::Luopan));
    assert!(!host.state().soa.has(soa::Key::FistfulOfHomelandSoil));
    assert_eq!(talk(&mut host, soa::SYLVIE), Some(soa::LUOPANS_LUOPAN));
    let mut cp = host.checkpoint();
    let mut r = cp.soa;
    assert!(r.warm());
    cp.soa = r;
    host.restore(cp).unwrap();
    assert!(!host.state().career.job_unlocked(Job::Geomancer));
    assert_eq!(talk(&mut host, soa::SYLVIE), Some(soa::LUOPANS_DONE));
    let s = host.state();
    assert!(s.career.job_unlocked(Job::Geomancer));
    assert_eq!(s.soa.luopans(), soa::COMPLETED);
    assert!(s.soa.has(soa::Key::JobGestureGeomancer));
    for item in [
        world_core::inventory::Item::IndiPoison,
        world_core::inventory::Item::MatreBell,
    ] {
        assert_eq!(s.inventory.count(item), 1, "{item:?}");
    }
    // re817: drop items ride the inventory record (no new save record).
    let mut cp = host.checkpoint();
    assert!(cp.data_mut().inventory.add(crystal, 12));
    assert!(
        !cp.data_mut().inventory.add(crystal, 1),
        "a stack of twelve"
    );
    assert!(cp.data_mut().inventory.add(log, 1));
    host.restore(cp).unwrap();
    // Save/Continue: save165 in journal147.
    host.save(&store(256), camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    assert_eq!(fs::read(&path).unwrap()[8..12], 147u32.to_le_bytes());
    let record = host.state().soa;
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store(256));
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().soa, record);
    assert!(host.state().career.job_unlocked(Job::RuneFencer));
    assert!(host.state().career.job_unlocked(Job::Geomancer));
    assert_eq!(host.state().inventory.count(crystal), 12);
    assert_eq!(host.state().inventory.count(log), 1);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}
