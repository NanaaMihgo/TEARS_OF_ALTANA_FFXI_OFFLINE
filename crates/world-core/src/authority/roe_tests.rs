//! Records of Eminence through the authority.
use super::*;
use crate::collision::CollisionWorld;
use crate::inventory::Item;
use crate::roe;
use crate::warp_network as wn;
use glam::{Vec2, Vec3};

/// The first list complete, for tests that count experience or gil.
pub(super) fn basics_done(host: &mut Authority) {
    let ledger = &mut host.state.roe.ledger;
    for o in crate::objectives::all() {
        if o.list == crate::objectives::BASICS {
            ledger.complete(o, 0);
        }
    }
}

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
    // And 300 for the first "Vanquish 1 Enemy" of the basics.
    assert_eq!(h.state.roe.sparks(), 1200);
    assert!(h.state.roe.ledger.completed(2));
    assert!(h.state.eminence_lines()[0].ends_with("complete for today."));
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
        // (Speaking alone pays "First Step Forward".)
        basics_done(&mut h);
        assert!(h.state.npcs.iter().any(|n| n.id == site.id), "{name}");
        assert!(send(&mut h, Command::Interact), "{name} speaks");
        assert_eq!(h.state.warp_site().map(|s| s.id), Some(site.id));
        let menu = h.state.warp_menu().expect(name);
        // The categories first, then the rows of the one opened.
        assert!(menu.entries.iter().all(|e| e.blocker.is_none()));
        let mut rows = 0;
        for e in &menu.entries {
            assert!(send(&mut h, Command::Warp(e.choice)));
            rows += h.state.warp_menu().unwrap().entries.len() - 1;
            assert!(send(&mut h, Command::Warp(wn::Choice::Eminence(roe::BACK))));
        }
        assert_eq!(rows, roe::offers().len());
        assert!(send(&mut h, Command::Warp(menu.entries[0].choice)));
        let mut menu = h.state.warp_menu().unwrap();
        menu.entries.remove(0);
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
    let last = (0..roe::OPEN).rfind(|r| roe::is_row(*r)).unwrap();
    for row in [0, roe::OPEN + 3, roe::BACK, last] {
        let r = Request {
            sequence: 7,
            command: Command::Warp(wn::Choice::Eminence(row)),
        };
        let mut bytes = r.encode().unwrap();
        assert_eq!(Request::decode(&bytes).unwrap(), r);
        for bad in [last + 1, roe::OPEN, roe::OPEN + 12] {
            bytes[21] = bad;
            assert!(Request::decode(&bytes).is_err());
        }
    }
}

/// The objectives over the authority: one is taken on by its command, its
/// deed read from the battle log, and the first completion pays its items.
#[test]
fn an_objective_counts_the_log_and_pays_its_items_once() {
    use crate::battle::Kind;
    use crate::field_drops::Event;
    let mut h = host(100, glam::Vec3::ZERO);
    assert!(send(&mut h, Command::Objective(71)));
    assert_eq!(h.state.roe.ledger.count(71), Some(0));
    let loot = |h: &mut Authority| {
        for _ in 0..10 {
            let now = h.state.clock.ticks();
            let drop = Event::Obtained(Item::FireCrystal);
            h.state.battle.push(now, Kind::FieldDrop(drop));
            h.advance(1. / 60.).unwrap();
        }
    };
    loot(&mut h);
    assert!(h.state.roe.ledger.completed(71));
    assert_eq!(h.state.roe.sparks(), 600);
    assert_eq!(h.state.roe.ledger.count(71), Some(0), "repeats");
    loot(&mut h);
    assert_eq!(h.state.roe.sparks(), 800, "the second time pays once");
    // Given up by the same command.
    assert!(send(&mut h, Command::Objective(71)));
    assert_eq!(h.state.roe.ledger.count(71), None);
    // A level reached before the objective was taken counts.
    let level = crate::objectives::all()
        .iter()
        .find(|o| matches!(o.counts, crate::objectives::Counts::Quest(..)))
        .unwrap();
    let crate::objectives::Counts::Quest(log, id) = level.counts else {
        unreachable!()
    };
    h.state
        .quest_log
        .mark(log, id, crate::quest_log::Status::Completed);
    assert!(send(&mut h, Command::Objective(level.id)));
    for _ in 0..61 {
        h.advance(1. / 60.).unwrap();
    }
    assert!(h.state.roe.ledger.completed(level.id));
}

/// A few ticks (a sixtieth of a second alone can fall short of one).
fn look(h: &mut Authority) {
    for _ in 0..3 {
        h.advance(1. / 60.).unwrap();
    }
}

/// The first line of an area's battle log counts: an alter ego called at
/// once on arrival completes "Call Forth an Alter Ego" and its own, also
/// after a restore begins the log again.
#[test]
fn the_first_deed_after_an_arrival_counts() {
    use crate::battle::Kind;
    use crate::trust::Event;
    let mut h = host(100, Vec3::ZERO);
    let call = |h: &mut Authority, name| {
        // The day is announced once a day: none of its lines goes before.
        assert!(h.state.battle.entries().is_empty());
        let now = h.state.clock.ticks();
        h.state.battle.push(now, Kind::Trust(Event::Called(name)));
        look(h);
    };
    look(&mut h);
    call(&mut h, "Valaineral");
    assert!(
        h.state.roe.ledger.completed(932),
        "{:?} {:?}",
        h.state.roe.ledger.count(932),
        h.state.battle.entries()
    );
    assert!(h.state.roe.ledger.completed(933));
    let saved = h.checkpoint();
    h.restore(saved).unwrap();
    call(&mut h, "Tenzen");
    assert!(h.state.roe.ledger.completed(935));
}

/// The day's objective pays once in its day: neither more deeds, a save
/// and load, nor another area begins it again; the next day brings another.
#[test]
fn the_objective_of_the_day_does_not_repeat() {
    let mut h = host(100, Vec3::ZERO);
    let day = day_of(roe::Counts::Defeats("beast"));
    set_day(&mut h, day);
    let beast = monster("beast");
    for _ in 0..20 {
        roe_actions::defeat(&mut h.state, 50, beast);
    }
    assert!(h.state.roe.done(day));
    let sparks = h.state.roe.sparks();
    let saved = h.checkpoint();
    h.restore(saved).unwrap();
    // Another area: the record and the clock go along.
    let mut next = host(101, Vec3::ZERO).with_session(h.state());
    next.state.clock = h.state.clock;
    for h in [&mut h, &mut next] {
        for _ in 0..40 {
            look(h);
            roe_actions::defeat(&mut h.state, 50, beast);
        }
        assert!(h.state.roe.done(day));
        assert_eq!(h.state.roe.sparks(), sparks);
    }
    set_day(&mut h, day + 1);
    look(&mut h);
    assert!(!h.state.roe.done(day + 1));
}

/// Speaking with a Records of Eminence person completes "First Step
/// Forward", and nothing else does; the basics are neither taken nor given
/// up.
#[test]
fn first_step_forward_is_speaking_with_one_of_them() {
    let (zone, name) = roe::SELLERS[1];
    let site = wn::area_sites(zone).find(|s| s.name == name).unwrap();
    let mut h = host(zone, site.at.position);
    assert!(!send(&mut h, Command::Objective(1)));
    assert_eq!(h.state.roe.ledger.count(1), Some(0));
    look(&mut h);
    assert!(!h.state.roe.ledger.completed(1));
    assert!(send(&mut h, Command::Interact));
    assert!(
        h.state.roe.ledger.completed(1),
        "{:?} {:?}",
        h.state.roe.ledger.count(1),
        h.state.battle.entries()
    );
}
