//! Abyssea's notorious monsters in play (`crate::abyssea_nms`): the ???
//! take their items or key items and call their monsters, a called
//! monster's defeat pays its drops, atma and key items, and each area
//! quest's notorious monster ends its quest.
use super::abyssea_nm_actions::{self as nm, talk, up};
use super::*;
use crate::abyssea as ab;
use crate::abyssea_nms::{self as nms, Log, Needs};
use crate::inventory::Item;
use crate::quest_log::{self as ql, Status};
use glam::{Vec2, Vec3};
use std::collections::BTreeSet;

/// A host in `zone` on a floor under every ??? of the zone (engine frame),
/// the character beside the first.
fn host(zone: u16) -> Authority {
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .unwrap_or_else(|| panic!("zone {zone} is built"))
        .scene;
    let floors: Vec<Vec3> = nms::pops()
        .iter()
        .filter(|p| p.zone == zone)
        .map(|p| p.spot())
        .collect();
    let spawn = floors[0] + Vec3::new(0., 0., 3.);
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
    let mut triangles = Vec::new();
    for f in &floors {
        let (x, y, z, d) = (f.x, f.y, f.z, 14.);
        triangles.push([[x - d, y, z - d], [x + d, y, z + d], [x + d, y, z - d]]);
        triangles.push([[x - d, y, z - d], [x - d, y, z + d], [x + d, y, z + d]]);
    }
    let mut h = Authority::new_area(
        CollisionWorld::new(triangles),
        Vec2::new(spawn.x, spawn.z),
        scene,
        area,
    )
    .unwrap();
    nm::arrive(h.state.as_mut());
    // Campaign play (outside it nothing drops).
    h.state.as_mut().career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    h
}

fn placed(h: &Authority, id: u32) -> bool {
    h.state.npcs.iter().any(|n| n.id == id)
}

/// The ??? of `zone` that calls the monster named `name` (the first).
fn qm(zone: u16, name: &str) -> &'static nms::Pop {
    nms::pops()
        .iter()
        .find(|p| p.zone == zone && nms::name(p.monster) == name)
        .unwrap_or_else(|| panic!("{zone} {name}"))
}

/// Defeat monster `id` the way a won round does: its drop list, its atma
/// and key items, the quest log's defeat steps; then the calls settle.
fn defeat(h: &mut Authority, id: u32) {
    let state = h.state.as_mut();
    super::field_drop_actions::defeat(state, 1, id);
    super::abyssea_actions::defeat(state, id, crate::abyssea_atma::Kill::Physical);
    super::quest_log_actions::defeated(state, id);
    super::abyssea_nm_actions::defeated(state, id);
    h.settle_abyssea_nms();
}

/// Defeat field monster `id` until `item` drops (each defeat a new draw:
/// the session's win count moves on); the other drops are thrown away.
fn hunt(h: &mut Authority, id: u32, item: u16) {
    let wanted = Item::decode(u32::from(item)).unwrap();
    let bag = h.state.inventory;
    for _ in 0..40_000u32 {
        let state = h.state.as_mut();
        state.progression.wins += 1;
        super::field_drop_actions::defeat(state, 1, id);
        let got = state.inventory.count(wanted);
        state.inventory = bag;
        assert!(got == 0 || state.inventory.add(wanted, got));
        state.treasure = Default::default();
        if got > 0 {
            return;
        }
    }
    panic!("{id:#010x} never dropped {item}");
}

/// A placed field monster of `zone` whose LandSandBoat template begins
/// `template`.
fn field(zone: u16, template: &str) -> u32 {
    let tables = crate::lsb_mobs::tables().unwrap();
    crate::field_spawns::zone_spawns(zone)
        .find(|s| {
            s.lsb
                .and_then(|l| tables.spawn(l))
                .is_some_and(|p| p.template.starts_with(template))
        })
        .unwrap_or_else(|| panic!("{zone} {template}"))
        .id
}

/// Call the monster of ??? `p` (its items or key items held) and defeat
/// it.
fn call_and_defeat(h: &mut Authority, p: &nms::Pop) {
    assert!(placed(h, p.id), "{:#010x}", p.id);
    assert!(talk(h.state.as_mut(), p.id), "{}", nms::name(p.monster));
    h.summon_quest_spawns().unwrap();
    assert!(h.state.quest_spawn_present(p.monster));
    defeat(h, p.monster);
    assert!(!up(&h.state, p.monster));
    assert!(!h.state.quest_spawn_present(p.monster));
}

fn done_truth() -> ab::Record {
    let mut r = ab::Record::default();
    assert!(r.journey_arrived() && r.journey_done());
    assert!(r.truth_entered() && r.truth_done());
    r
}

/// The area quest of the maw zone `maw_zone` begun at its maw (Dawn of
/// Death under way, a stone held): the character's ledger and record.
fn begun(maw_zone: u16, quest: u16) -> (ql::Ledger, ab::Record) {
    let maw = ab::maws()
        .iter()
        .find(|m| m.zone == maw_zone && m.side == ab::Side::Entrance)
        .unwrap();
    let mut h = super::abyssea_tests::area(maw_zone, maw.position);
    h.state.as_mut().abyssea = done_truth();
    abyssea_actions::sync_ledger(h.state.as_mut());
    assert!(quest_log_actions::talk(h.state.as_mut(), maw.id));
    assert_eq!(h.state.quest_log.status(8, quest), Status::Accepted);
    (h.state.quest_log, h.state.abyssea)
}

/// Back through the maw: the area quest completes.
fn finish(maw_zone: u16, quest: u16, ledger: ql::Ledger, record: ab::Record) -> Authority {
    let maw = ab::maws()
        .iter()
        .find(|m| m.zone == maw_zone && m.side == ab::Side::Entrance)
        .unwrap();
    let mut h = super::abyssea_tests::area(maw_zone, maw.position);
    h.state.as_mut().quest_log = ledger;
    h.state.as_mut().abyssea = record;
    quest_log_actions::arrive(h.state.as_mut());
    assert_eq!(h.state.quest_log.status(8, quest), Status::Completed);
    h
}

/// A Goldstruck Gigas end to end: the Gigas of Abyssea - La Theine drop
/// the Trophy Shield, Oversized Sock and Massive Armband; their ??? call
/// Adamastor, Pantagruel and Grandgousier until each gives its key item;
/// the three key items call Briareus at his ???; his defeat (his atma)
/// moves the quest on, and the way back through La Theine Plateau's maw
/// completes it with the second Lunar Abyssite.
#[test]
fn a_goldstruck_gigas_is_won_from_the_field_gigas_to_briareus() {
    let (ledger, record) = begun(102, 163);
    let mut h = host(132);
    h.state.as_mut().quest_log = ledger;
    h.state.as_mut().abyssea = record;
    for (template, item, name, key) in [
        ("Bathyal_Gigas", 2894, "Adamastor", 1482),
        ("Hadal_Gigas", 2895, "Pantagruel", 1483),
        ("Demersal_Gigas", 2896, "Grandgousier", 1484),
    ] {
        let p = qm(132, name);
        assert_eq!(p.needs, Needs::Items(vec![item]));
        // Without its item it names what it asks for.
        assert!(!talk(h.state.as_mut(), p.id));
        let mut calls = 0;
        while !h.state.quest_log.has_key(key) {
            hunt(&mut h, field(132, template), item);
            call_and_defeat(&mut h, p);
            assert_eq!(h.state.craft_held(item), 0);
            calls += 1;
            assert!(calls < 200, "{name}");
        }
    }
    let briareus = qm(132, "Briareus");
    assert_eq!(briareus.needs, Needs::Keys(vec![1482, 1483, 1484]));
    assert!(h
        .state
        .battle
        .entries()
        .iter()
        .any(|e| matches!(e.kind, crate::battle::Kind::AbysseaNm(Log::Obtained(1482)))));
    call_and_defeat(&mut h, briareus);
    for key in [1482, 1483, 1484] {
        assert!(!h.state.quest_log.has_key(key));
    }
    assert!(h
        .state
        .battle
        .entries()
        .iter()
        .any(|e| matches!(e.kind, crate::battle::Kind::AbysseaNm(Log::Spent(1484)))));
    // Atma of the Stout Arm.
    let stout = crate::abyssea_atma::yields(132, "Briareus").next().unwrap();
    assert!(h.state.abyssea.has_atma(stout.index));
    let gigas = ql::chain(8, 163).unwrap();
    assert_eq!(h.state.quest_log.steps_done(gigas), 2);
    let back = finish(102, 163, h.state.quest_log, h.state.abyssea);
    assert_eq!(back.state.abyssea.lunar(), 1);
}

/// Each area quest whose ??? LandSandBoat fills: its notorious monster,
/// called at its ??? with its key items, ends the quest's defeat step, and
/// the way back through its maw completes it.
#[test]
fn each_carried_area_quests_monster_is_called_with_its_key_items_and_ends_its_quest() {
    for (maw_zone, quest, zone, name) in [
        (108, 164, 15, "Kukulkan"),
        (117, 165, 45, "Glavoid"),
        (102, 163, 132, "Briareus"),
        (118, 174, 215, "Itzpapalotl"),
        (107, 176, 218, "Bennu"),
        (106, 178, 254, "Amphitrite"),
    ] {
        let (ledger, record) = begun(maw_zone, quest);
        let mut h = host(zone);
        h.state.as_mut().quest_log = ledger;
        h.state.as_mut().abyssea = record;
        let p = qm(zone, name);
        let Needs::Keys(keys) = &p.needs else {
            panic!("{name} takes key items");
        };
        assert!(!talk(h.state.as_mut(), p.id), "{name}");
        for k in keys {
            assert!(h.state.as_mut().quest_log.give_key(*k));
        }
        call_and_defeat(&mut h, p);
        let chain = ql::chain(8, quest).unwrap();
        assert_eq!(h.state.quest_log.steps_done(chain), 2, "{name}");
        finish(maw_zone, quest, h.state.quest_log, h.state.abyssea);
    }
}

/// Every ??? of the six areas calls one monster of its own area that a
/// quest monster row carries, and an arrival sends a called monster away.
#[test]
fn a_call_is_session_state() {
    let mut h = host(15);
    let alkonost = qm(15, "Alkonost");
    assert!(placed(&h, alkonost.id));
    assert!(h.state.as_mut().craft_give(2912, 1));
    assert!(talk(h.state.as_mut(), alkonost.id));
    assert!(up(&h.state, alkonost.monster));
    // While it stands the ??? answers nothing.
    assert!(h.state.as_mut().craft_give(2912, 1));
    assert!(!talk(h.state.as_mut(), alkonost.id));
    nm::arrive(h.state.as_mut());
    assert!(!up(&h.state, alkonost.monster));
    assert!(talk(h.state.as_mut(), alkonost.id));
    // The ??? page names its item.
    let page = &h
        .state
        .npcs
        .iter()
        .find(|n| n.id == alkonost.id)
        .unwrap()
        .pages[0];
    assert!(page.ends_with("Gt. Bugard Tusk."), "{page}");
}

/// What the placed population yields today: every item the field
/// monsters drop, every key item their notorious monsters give, and every
/// called monster whose items or key items those (and the called
/// monsters' own drops and key items) supply, to a fixed point. Returns
/// the names of the monsters that can be called.
fn reachable() -> BTreeSet<(u16, String)> {
    let mut items: BTreeSet<(u16, u16)> = BTreeSet::new();
    let mut keys: BTreeSet<u16> = BTreeSet::new();
    for zone in nms::AREAS {
        for s in crate::field_spawns::zone_spawns(zone) {
            if let Some(src) = crate::field_drops::source(s.id) {
                for r in crate::field_drops::rolls(src.zone, &src.template) {
                    items.extend(r.items.iter().map(|(i, _)| (zone, *i)));
                }
            }
            if s.condition.notorious() {
                keys.extend(nms::key_drops(&s.name));
            }
        }
    }
    let mut called: BTreeSet<(u16, String)> = BTreeSet::new();
    loop {
        let before = called.len();
        for p in nms::pops() {
            let ok = match &p.needs {
                Needs::Items(i) => i.iter().all(|i| items.contains(&(p.zone, *i))),
                Needs::Keys(k) => k.iter().all(|k| keys.contains(k)),
            };
            if ok && called.insert((p.zone, nms::name(p.monster))) {
                let s = crate::quest_spawns::spawn(p.monster).unwrap();
                for r in crate::field_drops::rolls(p.zone, &s.name.replace(' ', "_")) {
                    items.extend(r.items.iter().map(|(i, _)| (p.zone, *i)));
                }
                keys.extend(nms::key_drops(&s.name));
            }
        }
        if called.len() == before {
            return called;
        }
    }
}

/// With field spawn revision 26 the placed population reaches five of the
/// six areas' notorious monsters. Glavoid waits: Muscaliet's Resilient Mane
/// drops from the Hieracosphinx, whose spawns the engine's LandSandBoat
/// spawn extract does not hold (docs/STATUS.md).
#[test]
fn the_placed_population_reaches_five_area_quests_monsters() {
    let called = reachable();
    let finals = [
        (15, "Kukulkan"),
        (45, "Glavoid"),
        (132, "Briareus"),
        (215, "Itzpapalotl"),
        (218, "Bennu"),
        (254, "Amphitrite"),
    ];
    let won: Vec<&str> = finals
        .iter()
        .filter(|(z, n)| called.contains(&(*z, n.to_string())))
        .map(|(_, n)| *n)
        .collect();
    assert_eq!(
        won,
        ["Kukulkan", "Briareus", "Itzpapalotl", "Bennu", "Amphitrite"],
        "{called:?}"
    );
    assert!(!called.contains(&(45, "Muscaliet".to_string())));
}

/// Move the session's draws on (each defeat a new draw).
fn next_draw(h: &mut Authority) {
    h.state.as_mut().progression.wins += 1;
}

/// Obtain key item `key` in `zone` the way a player does: defeat the field
/// notorious monster that gives it, or call (with its own pops, obtained
/// the same way) and defeat the called one, until it is given.
fn obtain_key(h: &mut Authority, zone: u16, key: u16, depth: u8) {
    assert!(depth < 8, "{key}");
    let holder = crate::field_spawns::zone_spawns(zone)
        .find(|s| s.condition.notorious() && nms::key_drops(&s.name).contains(&key));
    let caller = nms::pops().iter().find(|p| {
        p.zone == zone
            && crate::quest_spawns::spawn(p.monster)
                .is_some_and(|s| nms::key_drops(&s.name).contains(&key))
    });
    for _ in 0..400 {
        if h.state.quest_log.has_key(key) {
            return;
        }
        next_draw(h);
        if let Some(s) = holder {
            defeat(h, s.id);
        } else {
            let p = caller.unwrap_or_else(|| panic!("no source of key item {key}"));
            obtain_pops(h, p, depth + 1);
            call_and_defeat(h, p);
        }
    }
    panic!("key item {key} never given");
}

/// Obtain item `item` in `zone`: from a placed field monster that drops
/// it, else from a called monster that drops it.
fn obtain_item(h: &mut Authority, zone: u16, item: u16, depth: u8) {
    assert!(depth < 8, "{item}");
    if h.state.craft_held(item) > 0 {
        return;
    }
    let drops = |zone: u16, template: &str| {
        crate::field_drops::rolls(zone, template)
            .iter()
            .any(|r| r.items.iter().any(|(i, _)| *i == item))
    };
    if let Some(s) = crate::field_spawns::zone_spawns(zone).find(|s| {
        crate::field_drops::source(s.id).is_some_and(|src| drops(src.zone, &src.template))
    }) {
        if s.condition.notorious() {
            for _ in 0..400 {
                next_draw(h);
                defeat(h, s.id);
                if h.state.craft_held(item) > 0 {
                    return;
                }
            }
            panic!("{item} never dropped");
        }
        hunt(h, s.id, item);
        return;
    }
    let p = nms::pops()
        .iter()
        .find(|p| {
            p.zone == zone
                && crate::quest_spawns::spawn(p.monster)
                    .is_some_and(|s| drops(zone, &s.name.replace(' ', "_")))
        })
        .unwrap_or_else(|| panic!("no source of item {item}"));
    for _ in 0..400 {
        next_draw(h);
        obtain_pops(h, p, depth + 1);
        call_and_defeat(h, p);
        if h.state.craft_held(item) > 0 {
            return;
        }
    }
    panic!("{item} never dropped");
}

/// Obtain every item or key item ??? `p` asks for.
fn obtain_pops(h: &mut Authority, p: &nms::Pop, depth: u8) {
    match &p.needs {
        Needs::Items(items) => {
            for i in items {
                obtain_item(h, p.zone, *i, depth);
            }
        }
        Needs::Keys(keys) => {
            for k in keys {
                obtain_key(h, p.zone, *k, depth);
            }
        }
    }
}

/// The five reachable area quests end to end from the placed population:
/// each pop item from a field monster (or a called monster's drops), each
/// key item from a field notorious monster or a called one, the area's
/// notorious monster at its ???; its defeat moves the quest on and the way
/// back through its maw completes it.
#[test]
fn five_area_quests_are_won_from_the_placed_population() {
    for (maw_zone, quest, zone, name) in [
        (108, 164, 15, "Kukulkan"),
        (102, 163, 132, "Briareus"),
        (118, 174, 215, "Itzpapalotl"),
        (107, 176, 218, "Bennu"),
        (106, 178, 254, "Amphitrite"),
    ] {
        let (ledger, record) = begun(maw_zone, quest);
        let mut h = host(zone);
        h.state.as_mut().quest_log = ledger;
        h.state.as_mut().abyssea = record;
        let p = qm(zone, name);
        obtain_pops(&mut h, p, 0);
        call_and_defeat(&mut h, p);
        let chain = ql::chain(8, quest).unwrap();
        assert_eq!(h.state.quest_log.steps_done(chain), 2, "{name}");
        finish(maw_zone, quest, h.state.quest_log, h.state.abyssea);
    }
}
