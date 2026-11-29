//! re803: Abyssea end to end through the host. "A Journey Begins" at Port
//! Jeuno (its arrival event 324, Joachim's 325 and the first Traverser
//! Stone); La Theine Plateau's Cavernous Maw does nothing below main level
//! 30 and carries a character of 30 into Abyssea - La Theine after its owned
//! event 218; the visit starts with hidden time ("The Truth Beckons"
//! advances); the Conflux Surveyor turns a stone into 30 minutes of visitant
//! status; a won fight pays cruor; the first Veridical Conflux is activated
//! for its cruor; Save/Continue keeps AYS1 (save163/journal145); the area's
//! own maw carries the character back and stores the visitant time left;
//! hidden time running out ejects, and the searing ward tethers.
use super::*;
use crate::identity::{Appearance, CharacterEntry};
use glam::{Vec2, Vec3};
use std::{fs, sync::Arc};
use world_core::{
    abyssea as ab,
    area::{Binding, Definition},
    authority::{Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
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
/// Flat 80 m floors at the height of each centre.
fn floor(centres: &[Vec3]) -> CollisionWorld {
    const H: f32 = 40.;
    CollisionWorld::new(centres.iter().flat_map(|c| {
        let (x, y, z) = (c.x, c.y, c.z);
        [
            [[x - H, y, z - H], [x + H, y, z + H], [x + H, y, z - H]],
            [[x - H, y, z - H], [x - H, y, z + H], [x + H, y, z + H]],
        ]
    }))
}
/// An area of `zone` with floors at `centres`, spawning at the first.
fn area(zone: u16, centres: &[Vec3]) -> Authority {
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: scene(zone),
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            centres[0],
        )
        .unwrap(),
    );
    Authority::new_area(floor(centres), Vec2::ZERO, scene(zone), definition).unwrap()
}
/// La Theine Plateau around its Abyssea maw.
fn la_theine() -> Authority {
    let m = ab::maws().iter().find(|m| m.zone == 102).unwrap();
    area(102, &[m.position + Vec3::new(6., 0., 0.)])
}
/// Abyssea - La Theine around the maw's arrival, its own maw, the Conflux
/// Surveyor and the first conflux (all inside the searing ward).
fn abyssea_la_theine() -> Authority {
    let exit = ab::maws().iter().find(|m| m.zone == 132).unwrap();
    let arrival = ab::maws()
        .iter()
        .find(|m| m.zone == 102)
        .unwrap()
        .destination
        .position;
    let surveyor = ab::services()
        .iter()
        .find(|s| s.zone == 132 && s.role == ab::Role::Surveyor)
        .unwrap()
        .position;
    let conflux = ab::conflux(132, 1).unwrap().at.position;
    // One floor at height 0 under all of them (each stands within 1.5 m).
    for p in [exit.position, surveyor, conflux] {
        assert!(p.y.abs() < 1.5 && p.distance(arrival) < 30.);
    }
    area(132, &[arrival.with_y(0.)])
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
/// Stand 1.2 m beside actor `id` of the area.
fn stand_by(host: &mut Host, id: u32) {
    let at = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == id)
        .unwrap_or_else(|| panic!("{id:#010x} stands in its area"))
        .position;
    let mut cp = host.checkpoint();
    cp.position = at + Vec3::new(1.2, 0., 0.);
    host.restore(cp).unwrap();
}
/// The main job at `level` (the typed career award).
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
fn tmp(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-{tag}-{}-{}-{}",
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

#[test]
fn a_journey_begins_at_port_jeuno_with_joachim() {
    let root = tmp("journey");
    let joachim = world_core::lsb_npcs::row(ab::JOACHIM).unwrap().position;
    let jeuno = save::SaveStore::new(&root, scene(ab::PORT_JEUNO));
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(
        area(ab::PORT_JEUNO, &[joachim + Vec3::new(3., 0., 0.)]),
        entry.gate(),
        jeuno,
    );
    entry
        .enter_with_starting_job("Traverser".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    assert!(host.state().npcs.iter().any(|n| n.id == ab::JOACHIM));
    // Below level 30 nothing happens.
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.state().abyssea.journey(), ab::JOURNEY_NONE);
    assert!(host.state().maw_event.is_none());
    level(&mut host, 30);
    host.advance(1. / 60.).unwrap();
    let s = host.state();
    assert_eq!(s.abyssea.journey(), ab::JOURNEY_ARRIVED);
    let (zone, event, _, _) = s.maw_event.unwrap();
    assert_eq!((zone, event), (ab::PORT_JEUNO, ab::JOURNEY_ARRIVAL_EVENT));
    // Joachim: event 325 and the first Traverser Stone; The Truth Beckons.
    stand_by(&mut host, ab::JOACHIM);
    assert!(send(&mut host, Command::Interact));
    let s = host.state();
    assert_eq!(s.maw_event.unwrap().1, ab::JOURNEY_EVENT);
    assert_eq!(
        (s.abyssea.journey(), s.abyssea.stones(), s.abyssea.truth()),
        (ab::JOURNEY_DONE, 1, ab::TRUTH_ACCEPTED)
    );
    assert!(s.battle.entries().iter().any(|e| matches!(
        e.kind,
        world_core::battle::Kind::Abyssea(ab::Event::JourneyBegins)
    )));
    assert!(send(&mut host, Command::CloseDialogue));
    // Before entering Abyssea Joachim waits (326).
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.state().maw_event.unwrap().1, ab::TRUTH_WAIT_EVENT);
    assert_eq!(host.state().abyssea.truth(), ab::TRUTH_ACCEPTED);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_la_theine_maw_carries_a_level_thirty_character_into_abyssea_and_back() {
    let root = tmp("abyssea");
    let plateau = save::SaveStore::new(&root, scene(102));
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(la_theine(), entry.gate(), plateau.clone());
    entry
        .enter_with_starting_job("Visitant".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let entrance = ab::maws().iter().position(|m| m.zone == 102).unwrap();
    let maw = ab::maws()[entrance];
    // Below level 30 the maw does nothing.
    stand_by(&mut host, maw.id);
    assert!(send(&mut host, Command::Interact));
    assert!(host.state().maw_event.is_none());
    assert!(host.state().warp_menu().is_none());
    assert!(send(&mut host, Command::CloseDialogue));
    // At 30: its owned event 218 (0, 1), then the passage.
    level(&mut host, 30);
    assert!(send(&mut host, Command::Interact));
    let (zone, event, _, params) = host.state().maw_event.unwrap();
    assert_eq!((zone, event), (102, 218));
    assert_eq!(params.unwrap()[..2], [0, 1]);
    let menu = host.state().warp_menu().unwrap();
    assert_eq!(menu.entries.len(), 1);
    let Choice::Go(key) = menu.entries[0].choice else {
        panic!("{menu:?}")
    };
    assert_eq!(key.network, Network::Abyssea);
    assert_eq!(menu.entries[0].blocker, None);
    assert!(send(&mut host, Command::Warp(Choice::Go(key))));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_service(), Some(scene(132)));
    let inside = save::SaveStore::new(&root, scene(132));
    host.service_travel(abyssea_la_theine(), inside.clone(), camera())
        .unwrap();
    assert_eq!(
        host.state().area.as_ref().unwrap().binding().area_ordinal,
        132
    );
    // The visit: five minutes of hidden time inside the searing ward.
    host.advance(1. / 60.).unwrap();
    let visit = host.state().abyssea_visit.unwrap();
    assert!(!visit.visitant && visit.seconds() <= ab::HIDDEN_SECONDS && visit.seconds() > 290);
    // The Conflux Surveyor: no stones, no rows.
    let surveyor = ab::services()
        .iter()
        .find(|s| s.zone == 132 && s.role == ab::Role::Surveyor)
        .unwrap();
    stand_by(&mut host, surveyor.id);
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.state().maw_event.unwrap().1, 2001);
    assert!(host.state().warp_menu().unwrap().entries.is_empty());
    assert!(send(&mut host, Command::CloseDialogue));
    // With a stone (A Journey Begins, given here) and some cruor.
    let mut cp = host.checkpoint();
    let mut r = cp.abyssea;
    assert!(r.journey_arrived() && r.journey_done());
    r.add_cruor(60);
    cp.abyssea = r;
    host.restore(cp).unwrap();
    host.authority.carry_abyssea(Some(visit));
    assert!(send(&mut host, Command::Interact));
    let menu = host.state().warp_menu().unwrap();
    assert_eq!(menu.entries.len(), 1);
    assert_eq!(menu.entries[0].choice, Choice::Abyssea(1));
    assert!(send(&mut host, Command::Warp(Choice::Abyssea(1))));
    let visit = host.state().abyssea_visit.unwrap();
    assert!(visit.visitant && visit.seconds() == ab::STONE_SECONDS);
    assert_eq!(host.state().abyssea.stones(), 0);
    // A won fight pays cruor (re803's engine-authored rule) is covered by
    // the authority; here the first conflux takes 50 of the 60 cruor.
    let conflux = ab::conflux(132, 1).unwrap();
    stand_by(&mut host, conflux.id);
    assert!(send(&mut host, Command::Interact));
    let menu = host.state().warp_menu().unwrap();
    assert_eq!(menu.entries[0].choice, Choice::Abyssea(ab::ACTIVATE));
    assert!(send(
        &mut host,
        Command::Warp(Choice::Abyssea(ab::ACTIVATE))
    ));
    assert!(host.state().abyssea.activated(132, 1));
    assert_eq!(host.state().abyssea.cruor(), 10);
    // Save/Continue: AYS1 in a save163 inside a journal145.
    host.save(&inside, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    assert_eq!(fs::read(&path).unwrap()[8..12], 145u32.to_le_bytes());
    let record = host.state().abyssea;
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(abyssea_la_theine(), entry.gate(), inside.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().abyssea, record);
    // Loaded inside Abyssea: a fresh visit with hidden time.
    host.advance(1. / 60.).unwrap();
    let mut visit = host.state().abyssea_visit.unwrap();
    assert!(!visit.visitant);
    // The area's own maw (event 200) carries the character back and stores
    // the visitant time left.
    visit.visitant = true;
    visit.ticks = 1_200 * ab::TICKS_PER_SECOND;
    host.authority.carry_abyssea(Some(visit));
    let exit = ab::maws().iter().find(|m| m.zone == 132).unwrap();
    stand_by(&mut host, exit.id);
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.state().maw_event.unwrap().1, 200);
    let menu = host.state().warp_menu().unwrap();
    let Choice::Go(back) = menu.entries[0].choice else {
        panic!("{menu:?}")
    };
    assert!(send(&mut host, Command::Warp(Choice::Go(back))));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_service(), Some(scene(102)));
    host.service_travel(la_theine(), plateau.clone(), camera())
        .unwrap();
    assert_eq!(
        host.state().area.as_ref().unwrap().binding().area_ordinal,
        102
    );
    assert_eq!(host.state().abyssea.stored(), 1_200);
    host.advance(1. / 60.).unwrap();
    assert!(host.state().abyssea_visit.is_none());
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn hidden_time_running_out_ejects_and_the_searing_ward_tethers() {
    let root = tmp("eject");
    let inside = save::SaveStore::new(&root, scene(132));
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(abyssea_la_theine(), entry.gate(), inside);
    entry
        .enter_with_starting_job("Ejected".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    host.advance(1. / 60.).unwrap();
    let visit = host.state().abyssea_visit.unwrap();
    // Outside the ward without visitant status: returned after 10 s.
    let ward = *ab::ward(132).unwrap();
    let conflux = ab::conflux(132, 1).unwrap().at.position;
    assert!(ward.holds(conflux));
    let mut cp = host.checkpoint();
    cp.position = Vec3::new(ward.min.x - 3., 0., ward.min.z + 30.);
    host.restore(cp).unwrap();
    host.authority.carry_abyssea(Some(visit));
    for _ in 0..(ab::TETHER_SECONDS + 1) * ab::TICKS_PER_SECOND {
        host.advance(1. / 60.).unwrap();
        if host.state().warp_request.is_some() {
            break;
        }
    }
    let request = host.state().warp_request.unwrap();
    assert_eq!(Some(request.key), ab::ward_key(132));
    assert!(host.state().battle.entries().iter().any(|e| matches!(
        e.kind,
        world_core::battle::Kind::Abyssea(ab::Event::Tether { first: true, .. })
    )));
    host.cancel_exit();
    // The hidden time running out sends the character out.
    let mut cp = host.checkpoint();
    cp.position = ward.tether.position;
    host.restore(cp).unwrap();
    host.authority.carry_abyssea(Some(ab::Visit {
        ticks: 3,
        ..ab::Visit::arrive(132)
    }));
    for _ in 0..6 {
        host.advance(1. / 60.).unwrap();
    }
    let request = host.state().warp_request.unwrap();
    assert_eq!(Some(request.key), ab::eject_key(132));
    assert_eq!(host.pending_service(), Some(scene(102)));
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// re810: Abyssea - Vunkerl around the Jugner Forest maw's arrival, its
/// Cruor Prospector and Atma Infusionist.
fn abyssea_vunkerl() -> Authority {
    let arrival = ab::maws()
        .iter()
        .find(|m| m.zone == 104)
        .unwrap()
        .destination
        .position;
    let service = |role| {
        ab::services()
            .iter()
            .find(|s| s.zone == 217 && s.role == role)
            .unwrap()
            .position
    };
    area(
        217,
        &[
            arrival,
            service(ab::Role::Prospector),
            service(ab::Role::Infusionist),
        ],
    )
}

#[test]
fn the_vunkerl_prospector_sells_the_lunar_abyssite_and_the_infusionist_infuses_atma() {
    use world_core::abyssea_atma as atma;
    let root = tmp("atma");
    let inside = save::SaveStore::new(&root, scene(217));
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(abyssea_vunkerl(), entry.gate(), inside.clone());
    entry
        .enter_with_starting_job("Infused".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    level(&mut host, 30);
    host.advance(1. / 60.).unwrap();
    // Hanuman's atma (he is a notorious monster of the population here) and
    // enough cruor for the Lunar Abyssite and one infusion.
    let ape = atma::yields(217, "Hanuman").next().unwrap();
    let mut cp = host.checkpoint();
    let mut r = cp.abyssea;
    r.add_cruor(atma::LUNAR_PRICE + atma::ATMA_PRICE);
    assert!(r.gain_atma(ape.index));
    cp.abyssea = r;
    host.restore(cp).unwrap();
    let visit = ab::Visit {
        visitant: true,
        ticks: 1_800 * ab::TICKS_PER_SECOND,
        ..ab::Visit::arrive(217)
    };
    host.authority.carry_abyssea(Some(visit));
    // The Prospector: the Lunar Abyssite row.
    let prospector = ab::services()
        .iter()
        .find(|s| s.zone == 217 && s.role == ab::Role::Prospector)
        .unwrap();
    stand_by(&mut host, prospector.id);
    assert!(send(&mut host, Command::Interact));
    let menu = host.state().warp_menu().unwrap();
    assert_eq!(menu.entries.len(), 1);
    assert_eq!(menu.entries[0].choice, Choice::Abyssea(atma::BUY_LUNAR));
    assert_eq!(menu.entries[0].blocker, None);
    assert!(send(
        &mut host,
        Command::Warp(Choice::Abyssea(atma::BUY_LUNAR))
    ));
    assert_eq!(host.state().abyssea.lunar(), 1);
    assert_eq!(host.state().abyssea.cruor(), atma::ATMA_PRICE);
    // The Infusionist: infuse the atma.
    let infusionist = ab::services()
        .iter()
        .find(|s| s.zone == 217 && s.role == ab::Role::Infusionist)
        .unwrap();
    stand_by(&mut host, infusionist.id);
    assert!(send(&mut host, Command::Interact));
    let menu = host.state().warp_menu().unwrap();
    let code = atma::ATMA_BASE + ape.index;
    assert_eq!(menu.entries[0].choice, Choice::Abyssea(code));
    assert_eq!(menu.entries[0].blocker, None);
    assert!(send(&mut host, Command::Warp(Choice::Abyssea(code))));
    assert_eq!(host.state().abyssea_visit.unwrap().atma[0], ape.index);
    assert_eq!(host.state().abyssea.cruor(), 0);
    assert!(host.state().battle.entries().iter().any(|e| matches!(
        e.kind,
        world_core::battle::Kind::Abyssea(ab::Event::Infused(i)) if i == ape.index
    )));
    // Save/Continue: AYA1 in a save164 inside a journal146; the infusion
    // is the visit's (a fresh visit after loading).
    host.save(&inside, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    assert_eq!(fs::read(&path).unwrap()[8..12], 146u32.to_le_bytes());
    let record = host.state().abyssea;
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(abyssea_vunkerl(), entry.gate(), inside);
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().abyssea, record);
    assert!(record.has_atma(ape.index) && record.lunar() == 1);
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.state().abyssea_visit.unwrap().atma, [0; atma::SLOTS]);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}
