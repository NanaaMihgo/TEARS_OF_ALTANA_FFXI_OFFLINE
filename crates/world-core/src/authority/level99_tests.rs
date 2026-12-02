//! The level-99 areas' ways in the authority: the Confluences' events and
//! answers, the gates and the ways taken at once.
use super::*;
use crate::collision::CollisionWorld;
use crate::level99_areas as l99;
use crate::warp_network as wn;

/// An area of `zone` on a wide flat floor at the height of `at` (engine
/// frame), a campaign character standing beside it.
fn host(zone: u16, at: Vec3) -> Authority {
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .unwrap()
        .scene;
    let spawn = at + Vec3::new(0., 0., 3.);
    let area = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6964,
                entity_source: 91,
                area_source: 92,
            },
            Vec::new(),
            spawn,
        )
        .unwrap(),
    );
    let (x, y, z) = (at.x, at.y, at.z);
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [
                [x - 300., y, z - 300.],
                [x + 300., y, z + 300.],
                [x + 300., y, z - 300.],
            ],
            [
                [x - 300., y, z - 300.],
                [x - 300., y, z + 300.],
                [x + 300., y, z + 300.],
            ],
        ]),
        Vec2::new(spawn.x, spawn.z),
        scene,
        area,
    )
    .unwrap();
    h.state.as_mut().career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    h
}

fn way(zone: u16, dest: u16) -> &'static l99::Way {
    &l99::ways()[usize::from(l99::way_into(zone, dest).unwrap())]
}

fn arrival(h: &Authority) -> Option<u16> {
    h.state
        .warp_request
        .and_then(|r| wn::destination(r.key))
        .map(|d| d.arrival.zone)
}

/// Misareaux Coast's Confluence plays 14; only the answer 1 keeps the way
/// to Escha - Ru'Aun, and Escha - Ru'Aun's plays 1 back.
#[test]
fn a_confluence_asks_before_it_carries_you() {
    let w = way(l99::MISAREAUX_COAST, l99::ESCHA_RUAUN);
    let mut h = host(l99::MISAREAUX_COAST, w.position);
    assert!(h.state.npcs.iter().any(|n| n.id == w.id));
    assert!(level99_actions::talk(h.state.as_mut(), w.id));
    assert_eq!(h.state.maw_event.map(|m| (m.0, m.1)), Some((25, 14)));
    assert_eq!(arrival(&h), Some(l99::ESCHA_RUAUN));
    assert_eq!(h.state.warp_request.unwrap().fee, 0);
    assert!(event_answer_actions::answer(
        h.state.as_mut(),
        25,
        14,
        true,
        0,
        300
    ));
    assert!(h.state.warp_request.is_none());
    assert!(level99_actions::talk(h.state.as_mut(), w.id));
    assert!(event_answer_actions::answer(
        h.state.as_mut(),
        25,
        14,
        true,
        1,
        300
    ));
    assert_eq!(arrival(&h), Some(l99::ESCHA_RUAUN));

    let back = way(l99::ESCHA_RUAUN, l99::MISAREAUX_COAST);
    let mut h = host(l99::ESCHA_RUAUN, back.position);
    assert!(level99_actions::talk(h.state.as_mut(), back.id));
    assert_eq!(h.state.maw_event.map(|m| (m.0, m.1)), Some((289, 1)));
    assert_eq!(arrival(&h), Some(l99::MISAREAUX_COAST));
}

/// Qufim Island's Confluence opens at Set Free; the telepoints carry you to
/// Reisenjima once A Land After Time is done, at once; the Ethereal Ingress
/// carries you back.
#[test]
fn the_gates_follow_the_rhapsodies() {
    let q = way(l99::QUFIM_ISLAND, l99::ESCHA_ZITAH);
    let mut h = host(l99::QUFIM_ISLAND, q.position);
    h.state.as_mut().rov = crate::rov::Record::at(crate::rov::EMISSARY, 1);
    assert!(!level99_actions::talk(h.state.as_mut(), q.id));
    assert!(h.state.warp_request.is_none());
    h.state.as_mut().rov = crate::rov::Record::at(crate::rov::SET_FREE, 1);
    assert!(level99_actions::talk(h.state.as_mut(), q.id));
    assert_eq!(h.state.maw_event.map(|m| (m.0, m.1)), Some((126, 65)));
    assert_eq!(arrival(&h), Some(l99::ESCHA_ZITAH));

    let t = crate::rov::TELEPOINTS[1];
    let mut h = host(t.zone, t.at);
    h.state.as_mut().rov = crate::rov::Record::at(crate::rov::LAND_AFTER_TIME, 1);
    assert!(!level99_actions::talk(h.state.as_mut(), t.id));
    h.state.as_mut().rov = crate::rov::Record::at(crate::rov::FATES_CALL, 1);
    assert!(level99_actions::talk(h.state.as_mut(), t.id));
    assert!(h.state.maw_event.is_none());
    assert_eq!(arrival(&h), Some(l99::REISENJIMA));
    let page = &h.state.npcs.iter().find(|n| n.id == t.id).unwrap().pages;
    assert_eq!(page, &vec![l99::text::TELEPOINT.to_owned()]);

    let i = way(l99::REISENJIMA, l99::LA_THEINE_PLATEAU);
    let mut h = host(l99::REISENJIMA, i.position);
    assert!(level99_actions::talk(h.state.as_mut(), i.id));
    assert_eq!(arrival(&h), Some(l99::LA_THEINE_PLATEAU));
    // The Ingress lands beside La Theine Plateau's telepoint.
    assert!(i.arrival.position.distance(t.at) < 5.);
}
