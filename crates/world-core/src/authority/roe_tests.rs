//! Records of Eminence through the authority.
use super::*;
use crate::collision::CollisionWorld;
use crate::inventory::Item;
use crate::roe;
use crate::warp_network as wn;
use glam::{Vec2, Vec3};

/// An Authority in `zone` on a flat floor, beside `at` (engine frame).
fn host(zone: u16, at: Vec3) -> Authority {
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .unwrap()
        .scene;
    let spawn = at + Vec3::Z * 1.5;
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
    let (x0, x1, y) = (-900., 900., at.y);
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [[x0, y, x0], [x1, y, x1], [x1, y, x0]],
            [[x0, y, x0], [x0, y, x1], [x1, y, x1]],
        ]),
        Vec2::new(spawn.x, spawn.z),
        scene,
        area,
    )
    .unwrap();
    h.state.career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    h.state.wallet = h.state.wallet.prepare();
    h
}

fn send(h: &mut Authority, command: Command) -> bool {
    let r = Request {
        sequence: h.next_sequence(),
        command,
    };
    h.receive(&r.encode().unwrap()).unwrap()
}

fn set_day(h: &mut Authority, day: u32) {
    h.state.clock =
        crate::clock::WorldClock::decode(u64::from(day) * 1440 * crate::clock::TICKS_PER_MINUTE)
            .unwrap();
}

fn day_of(counts: roe::Counts) -> u32 {
    (0..64)
        .find(|d| roe::objective(*d).counts == counts)
        .unwrap()
}

/// A West Ronfaure field monster of an ecosystem.
fn monster(kind: &str) -> u32 {
    crate::field_spawns::zone_spawns(100)
        .find(|s| roe::ecosystem(s.id) == Some(kind))
        .unwrap()
        .id
}

#[test]
fn field_monsters_count_by_ecosystem_and_the_reward_is_paid_once() {
    let mut h = host(100, Vec3::ZERO);
    set_day(&mut h, day_of(roe::Counts::Defeats("beast")));
    let day = roe::day(h.state.clock.ticks());
    let beast = monster("beast");
    roe_actions::defeat(&mut h.state, 0, beast);
    roe_actions::defeat(&mut h.state, 50, monster("vermin"));
    assert_eq!(h.state.roe.count(day), 0);
    for _ in 0..25 {
        roe_actions::defeat(&mut h.state, 50, beast);
    }
    assert!(h.state.roe.done(day));
    assert_eq!(h.state.roe.sparks(), 900);
    assert!(h.state.eminence_lines()[0].ends_with("complete."));
}

#[test]
fn midnight_brings_the_next_objective() {
    let mut h = host(100, Vec3::ZERO);
    set_day(&mut h, 3);
    roe_actions::tick(&mut h.state);
    let before = h.state.battle.clone();
    roe_actions::tick(&mut h.state);
    assert_eq!(h.state.battle, before, "announced once");
    set_day(&mut h, 4);
    roe_actions::tick(&mut h.state);
    assert_ne!(h.state.battle, before);
}

#[test]
fn a_seller_opens_the_shop_and_sells_for_sparks() {
    for (zone, name) in roe::SELLERS {
        let site = wn::area_sites(zone).find(|s| s.name == name).unwrap();
        let mut h = host(zone, site.at.position);
        assert!(h.state.npcs.iter().any(|n| n.id == site.id), "{name}");
        assert!(send(&mut h, Command::Interact), "{name} speaks");
        assert_eq!(h.state.warp_site().map(|s| s.id), Some(site.id));
        let menu = h.state.warp_menu().expect(name);
        assert_eq!(menu.entries.len(), roe::offers().len());
        assert!(
            menu.entries.iter().all(|e| e.blocker.is_some()),
            "no sparks"
        );
        // Earn 900 and buy the first row, an Instant Warp for 10.
        let day = day_of(roe::Counts::Seals);
        for _ in 0..3 {
            h.state.roe.count_deed(day, roe::Deed::Seal);
        }
        assert_eq!(roe::offers()[0].item, Item::InstantWarp);
        assert!(send(&mut h, Command::Warp(wn::Choice::Eminence(0))));
        assert_eq!(h.state.inventory.count(Item::InstantWarp), 1);
        assert_eq!(h.state.roe.sparks(), 890);
        assert!(h.state.warp_menu().is_some(), "the shop stays open");
    }
}

#[test]
fn a_shop_row_crosses_the_intent_protocol() {
    let last = u8::try_from(roe::offers().len() - 1).unwrap();
    for row in [0, last] {
        let r = Request {
            sequence: 7,
            command: Command::Warp(wn::Choice::Eminence(row)),
        };
        let mut bytes = r.encode().unwrap();
        assert_eq!(Request::decode(&bytes).unwrap(), r);
        bytes[21] = last + 1;
        assert!(Request::decode(&bytes).is_err());
    }
}
