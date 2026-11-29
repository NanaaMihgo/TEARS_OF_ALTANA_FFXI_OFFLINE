//! re848: The Celennia Memorial Library's History shelf answers from the
//! floor in front of it (its spot is set in the shelf, 1.5 m above the
//! floor) and plays its owned 1003 on SoA 2-5-1.
use super::*;

const LIBRARY: u64 = 0xc19c_d428_3f54_255e;

fn send(h: &mut Authority, command: Command) -> bool {
    let bytes = Request {
        sequence: h.next_sequence(),
        command,
    }
    .encode()
    .unwrap();
    h.receive(&bytes).unwrap()
}

/// The library over a flat floor at its retail height (2.15), the player
/// at `at`, SoA 2-5-1 current.
fn library(at: Vec3) -> Authority {
    let area = std::sync::Arc::new(
        crate::area::Definition::new(
            crate::area::Binding {
                scene: LIBRARY,
                area_ordinal: 284,
                entity_slot: 83919,
                entity_source: 1,
                area_source: 2,
            },
            vec![crate::area::Actor {
                id: 0x0111_cfff,
                source_row: 1,
                name: "Far row".into(),
                home: Vec3::new(250., 2.15, 250.),
                radius: 0.3,
                height: 1.8,
                role: crate::area::Role::Interactable,
            }],
        )
        .unwrap(),
    );
    let h = 2.15;
    let floor = CollisionWorld::new([
        [[-300., h, -300.], [300., h, 300.], [300., h, -300.]],
        [[-300., h, -300.], [-300., h, 300.], [300., h, 300.]],
    ]);
    let mut host = Authority::new_area(floor, Vec2::ZERO, LIBRARY, area).unwrap();
    let mut checkpoint = host.checkpoint();
    checkpoint.position = at;
    checkpoint.soa = crate::soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(crate::soa::THE_CELENNIA_MEMORIAL_LIBRARY)
        .unwrap();
    host.restore(checkpoint).unwrap();
    host.state.as_mut().career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    host
}

#[test]
fn the_history_shelf_answers_from_the_floor_in_front_of_it() {
    let mut host = library(Vec3::new(-115.2, 2.15, -90.98));
    let history = host
        .state
        .npcs
        .iter()
        .find(|n| n.id == crate::soa::HISTORY)
        .cloned();
    assert!(history.is_some(), "History is a talk target");
    assert!(send(&mut host, Command::Interact));
    let (zone, event, ..) = host.state.maw_event.unwrap();
    assert_eq!((zone, event), (284, crate::soa::HISTORY_EVENT));
    assert_eq!(host.state.soa.status(), 1);
}
