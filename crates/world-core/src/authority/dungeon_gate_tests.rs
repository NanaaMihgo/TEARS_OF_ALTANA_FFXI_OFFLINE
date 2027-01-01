//! The Eldieme Necropolis' and Garlaige Citadel's gates through the
//! authority (`crate::dungeon_gates`), the ??? with the pouch, the
//! astrolabe's seller, and both key items in the kept record.
use super::*;
use crate::dungeon_gates::{self as dg, Line};
use crate::field_doors::{Catalog, Door, ZoneDoors};
use std::sync::Arc;

const STONE: &str = "This door is made of solid stone.";

fn flat() -> CollisionWorld {
    CollisionWorld::new([
        [[-500., 0., -500.], [500., 0., 500.], [500., 0., -500.]],
        [[-500., 0., -500.], [-500., 0., 500.], [500., 0., 500.]],
    ])
}

fn host(zone: u16, doors: Vec<Door>, lines: Vec<(Line, &'static str)>) -> Authority {
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .unwrap()
        .scene;
    let area = Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6964,
                entity_source: 91,
                area_source: 92,
            },
            Vec::new(),
            Vec3::new(0., 0., 1.5),
        )
        .unwrap(),
    );
    Authority::new_area(flat(), Vec2::new(0., 1.5), scene, area)
        .unwrap()
        .with_field_doors(Arc::new(Catalog {
            floors: Vec::new(),
            zones: vec![ZoneDoors {
                zone,
                doors,
                locked: Some(STONE),
                lines,
            }],
        }))
}

/// A doorway across the walk along z, 3 m wide and tall, as the bake makes
/// a gate (locked: its plates move it).
fn gate(zone: u16, n: u32, tag: &[u8; 4], x: f32, z: f32) -> Door {
    Door {
        id: 0x0100_0000 | u32::from(zone) << 12 | n,
        name: "Gate".into(),
        tag: *tag,
        centre: Vec3::new(x, 1.5, z),
        extent: Vec3::new(3., 3., 0.3),
        yaw: 0.,
        locked: true,
        opens: Vec::new(),
    }
}

fn send(h: &mut Authority, command: Command) -> bool {
    let bytes = Request {
        sequence: h.next_sequence(),
        command,
    }
    .encode()
    .unwrap();
    h.receive(&bytes).unwrap()
}

fn place(h: &mut Authority, x: f32, z: f32) {
    h.state.player = crate::collision::Player::new(Vec3::new(x, 0., z));
}

fn wait(h: &mut Authority, ticks: u64) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}

/// Use door `id` from `at` and let the next step see it.
fn used(h: &mut Authority, id: u32, at: (f32, f32)) {
    place(h, at.0, at.1);
    assert!(send(h, Command::SelectTarget(Some(id))));
    assert!(send(h, Command::Interact));
}

fn said(h: &Authority, text: &str) -> usize {
    let entries = h.state.battle.entries();
    let line = |k: &crate::battle::Kind| match k {
        crate::battle::Kind::LimitBreakEvent(t) | crate::battle::Kind::PassageBlocked(t) => {
            *t == text
        }
        _ => false,
    };
    entries.iter().filter(|e| line(&e.kind)).count()
}

/// One gate of each group, twenty metres apart, and a plate by the first.
fn necropolis() -> (Authority, [u32; 4], u32) {
    let gates: Vec<Door> = [b"_5f1", b"_5f2", b"_5f3", b"_5f4"]
        .into_iter()
        .zip(0u32..)
        .map(|(tag, n)| gate(dg::ELDIEME, 0x172 + n, tag, 20. * n as f32, 5.))
        .collect();
    let ids = [0, 1, 2, 3].map(|n: usize| gates[n].id);
    let plate = Door {
        name: "East Plate".into(),
        centre: Vec3::new(4., 1., -4.),
        extent: Vec3::new(0.5, 0.5, 0.5),
        locked: false,
        opens: ids.to_vec(),
        ..gate(dg::ELDIEME, 0x186, b"_5fl", 0., 0.)
    };
    let id = plate.id;
    let mut doors = gates;
    doors.push(plate);
    (host(dg::ELDIEME, doors, Vec::new()), ids, id)
}

fn open(h: &Authority, ids: [u32; 4]) -> [bool; 4] {
    ids.map(|id| h.state.field_doors.is_open(id))
}

#[test]
fn a_switch_plate_turns_the_necropolis_gates_over() {
    let (mut h, ids, plate) = necropolis();
    // Two groups stand open from the start, for as long as nobody moves
    // them.
    assert_eq!(open(&h, ids), [true, false, true, false]);
    wait(&mut h, 20 * 60);
    assert_eq!(open(&h, ids), [true, false, true, false]);
    // A shut gate is a wall and says what it is made of.
    used(&mut h, ids[1], (20., 3.5));
    assert_eq!(said(&h, STONE), 1);
    assert_eq!(open(&h, ids), [true, false, true, false]);
    assert!(!h
        .state
        .field_doors
        .obstacles(Vec3::new(20., 0., 3.5))
        .is_empty());
    // An open one is passed, and a talk changes nothing about it.
    used(&mut h, ids[0], (0., 3.5));
    wait(&mut h, 60 * 60);
    assert!(h.state.field_doors.is_open(ids[0]));
    assert!(h
        .state
        .field_doors
        .obstacles(Vec3::new(0., 0., 3.5))
        .is_empty());
    used(&mut h, plate, (4., -2.5));
    wait(&mut h, 1);
    assert_eq!(open(&h, ids), [false, true, false, true]);
    assert!(!h.state.field_doors.is_open(plate));
    wait(&mut h, 60 * 60);
    assert_eq!(open(&h, ids), [false, true, false, true]);
    // And back again, by the nearest thing without a target.
    place(&mut h, 4., -3.);
    send(&mut h, Command::SelectTarget(None));
    assert!(send(&mut h, Command::Interact));
    wait(&mut h, 1);
    assert_eq!(open(&h, ids), [true, false, true, false]);
    assert!(h.state.field_doors.is_open(plate));
}

#[test]
fn a_gate_waits_for_whoever_stands_in_its_doorway() {
    let (mut h, ids, _) = necropolis();
    place(&mut h, 0., 5.);
    dungeon_gate_actions::talk(h.state.as_mut(), 0x010c_3186);
    wait(&mut h, 120);
    assert_eq!(open(&h, ids), [true, true, false, true]);
    place(&mut h, 0., 9.);
    wait(&mut h, 2);
    assert_eq!(open(&h, ids), [false, true, false, true]);
}

#[test]
fn the_astrolabe_opens_a_shut_gate_from_either_side() {
    let (mut h, ids, _) = necropolis();
    assert!(h.state.quest_log.give_key(dg::ASTROLABE));
    for z in [3.5, 6.5] {
        used(&mut h, ids[3], (60., z));
        assert!(h.state.field_doors.is_open(ids[3]), "{z}");
        wait(&mut h, dg::ASTROLABE_HOLD - 2);
        assert!(h.state.field_doors.is_open(ids[3]), "{z}");
        wait(&mut h, 4);
        assert!(!h.state.field_doors.is_open(ids[3]), "{z}");
    }
    assert_eq!(said(&h, STONE), 0);
    // A gate that stands open is not put on a hold by it.
    used(&mut h, ids[2], (40., 3.5));
    wait(&mut h, dg::ASTROLABE_HOLD + 10);
    assert!(h.state.field_doors.is_open(ids[2]));
}

/// Banishing Gate #2 with its outer side to +z; the words are made up.
fn citadel() -> (Authority, u32) {
    let door = gate(dg::GARLAIGE, 0x162, b"_5k9", 0., 5.);
    let id = door.id;
    let lines = vec![
        (Line::Wish, "WISH"),
        (Line::Power, "POWER"),
        (Line::Opens(2), "OPENS 2"),
        (Line::Closes(2), "CLOSES 2"),
    ];
    (host(dg::GARLAIGE, vec![door], lines), id)
}

#[test]
fn the_pouch_opens_a_banishing_gate_for_one() {
    let (mut h, id) = citadel();
    // Without it, and alone: the install's line and what would help.
    used(&mut h, id, (0., 6.5));
    assert_eq!((said(&h, "WISH"), said(&h, dg::HELPERS_NEEDED)), (1, 1));
    wait(&mut h, 200);
    assert!(!h.state.field_doors.is_open(id));
    assert!(h.state.quest_log.give_key(dg::POUCH));
    used(&mut h, id, (0., 6.5));
    assert_eq!(said(&h, "POWER"), 1);
    assert!(!h.state.field_doors.is_open(id), "it takes a moment");
    wait(&mut h, dg::POUCH_DELAY + 1);
    assert!(h.state.field_doors.is_open(id));
    wait(&mut h, dg::POUCH_HOLD - 5);
    assert!(h.state.field_doors.is_open(id));
    wait(&mut h, 10);
    assert!(!h.state.field_doors.is_open(id));
    // From the inner side too, without the line.
    used(&mut h, id, (0., 3.5));
    wait(&mut h, dg::POUCH_DELAY + 1);
    assert!(h.state.field_doors.is_open(id));
    assert_eq!((said(&h, "POWER"), said(&h, "CLOSES 2")), (1, 0));
}

#[test]
fn the_inner_side_of_a_banishing_gate_always_opens() {
    let (mut h, id) = citadel();
    used(&mut h, id, (0., 3.5));
    assert!(h.state.field_doors.is_open(id));
    assert_eq!(said(&h, "WISH"), 0);
}

#[test]
fn three_living_companions_near_the_gate_hold_its_plates() {
    use crate::party::Member;
    let (mut h, id) = citadel();
    let mut c = crate::jobs::Career::start_campaign(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    for m in [
        Member::SanDoriaHealer,
        Member::SanDoriaGuardian,
        Member::SanDoriaVanguard,
    ] {
        c.recruit_companion(m).unwrap();
        c.invite_companion(m).unwrap();
    }
    let at = Vec3::new(0., 0., 6.5);
    let mut party = crate::party_battle::State::adopt(c).unwrap();
    // Recruited, but not here yet.
    assert_eq!(dg::helpers(at, c, &party), 0);
    party.move_members(
        &Arc::new(flat()),
        c.party(),
        crate::party_battle::Movement {
            scene: crate::limit_break::GARLAIGE,
            owner: at,
            enemy: None,
            enemy_reach: crate::monster_size::DEFAULT_REACH,
            asleep: [false; 6],
            engaged: true,
        },
        &[],
        &mut Default::default(),
    );
    assert_eq!(dg::helpers(at, c, &party), 3);
    assert_eq!(dg::helpers(at + Vec3::X * 50., c, &party), 0);
    (h.state.career, h.state.party_battle) = (c, party);
    place(&mut h, at.x, at.z);
    assert!(dungeon_gate_actions::talk(h.state.as_mut(), id));
    assert!(h.state.field_doors.is_open(id));
    assert_eq!((said(&h, "OPENS 2"), said(&h, "WISH")), (1, 0));
    // It is held as long as its plates hold it, and its closing is told.
    let now = h.state.clock.ticks();
    let state = h.state.as_mut();
    let none: &[Vec3] = &[];
    let early = state
        .field_doors
        .settle_bodies(now + dg::plate_hold(2) - 1, none);
    assert!(early.is_empty());
    let closed = state
        .field_doors
        .settle_bodies(now + dg::plate_hold(2), none);
    assert_eq!(closed, [id]);
    dungeon_gate_actions::closed(state, &closed);
    assert_eq!(said(&h, "CLOSES 2"), 1);
    // One falls: the other two are not enough.
    let member = Member::SanDoriaHealer;
    party.hurt(member, party.actor(member).hp);
    assert_eq!(dg::helpers(at, c, &party), 2);
    h.state.party_battle = party;
    dungeon_gate_actions::talk(h.state.as_mut(), id);
    assert!(!h.state.field_doors.is_open(id));
    assert_eq!(said(&h, "WISH"), 1);
}

fn answer(h: &mut Authority, event: u16, played: bool, option: i32) {
    let zone = h.state.area.as_ref().unwrap().binding().area_ordinal;
    let frames = 60;
    event_answer_actions::answer(h.state.as_mut(), zone, event, played, option, frames);
}

fn event(h: &Authority) -> Option<(u32, u16, i32)> {
    let cue = h.state.resident_talk?;
    match cue.show {
        crate::lsb_talk::Show::Event { event, params } => Some((cue.actor, event, params[0])),
        _ => None,
    }
}

#[test]
fn the_pouch_lies_at_its_point_of_garlaige_citadel() {
    let point = crate::quest_log::points()
        .iter()
        .find(|p| p.zone == dg::GARLAIGE && p.name == dg::POUCH_POINT)
        .unwrap();
    for (played, option, held) in [(true, 1, true), (true, 2, false), (false, 0, true)] {
        let (mut h, _) = citadel();
        place(&mut h, point.at[0] + 1., point.at[2]);
        assert!(send(&mut h, Command::Interact));
        assert_eq!(event(&h), Some((point.id, dg::POUCH_EVENT, 0)));
        // A build without the event has given it by now, and says so.
        assert!(h.state.quest_log.has_key(dg::POUCH));
        let npc = h.state.npcs.iter().find(|n| n.id == point.id).unwrap();
        assert_eq!(npc.pages, [dg::GOT_POUCH]);
        // The log waits for the answer, then tells it once or not at all.
        let told = |h: &Authority| {
            let entries = h.state.battle.entries().iter();
            entries
                .filter(|e| e.kind.line().contains("Weighted Stones"))
                .count()
        };
        h.state.conversation.close();
        h.advance(0.1).unwrap();
        assert_eq!(told(&h), 0);
        answer(&mut h, dg::POUCH_EVENT, played, option);
        h.advance(0.1).unwrap();
        assert_eq!(told(&h), usize::from(held));
        assert_eq!(h.state.quest_log.has_key(dg::POUCH), held, "{option}");
        assert_eq!(said(&h, dg::GOT_POUCH), usize::from(held));
        assert!(!h.state.conversation.is_open());
        // Once: afterwards there is nothing.
        let serial = h.state.resident_talk.unwrap().serial;
        assert!(send(&mut h, Command::Interact));
        let again = h.state.resident_talk.unwrap().serial != serial;
        assert_eq!(again, !held);
    }
}

#[test]
fn churano_shurano_sells_the_astrolabe_once() {
    let seller = crate::lsb_npcs::rows()
        .iter()
        .find(|r| (r.zone, r.name) == dg::SELLER)
        .unwrap()
        .id;
    let mut h = host(238, Vec::new(), Vec::new());
    let gil = |h: &Authority| h.state.wallet.gil();
    assert!(h.state.wallet.credit(10_500));
    let before = gil(&h);
    assert!(dungeon_gate_actions::examine(h.state.as_mut(), seller));
    assert_eq!(event(&h), Some((seller, dg::OFFER, 10_000)));
    answer(&mut h, dg::OFFER, true, 0);
    assert!(!h.state.quest_log.has_key(dg::ASTROLABE) && gil(&h) == before);
    // Refused once, they make the other offer; an event that cannot play
    // sells nothing.
    dungeon_gate_actions::examine(h.state.as_mut(), seller);
    assert_eq!(event(&h), Some((seller, dg::OFFER_AGAIN, 10_000)));
    answer(&mut h, dg::OFFER_AGAIN, false, 0);
    assert!(!h.state.quest_log.has_key(dg::ASTROLABE) && gil(&h) == before);
    dungeon_gate_actions::examine(h.state.as_mut(), seller);
    answer(&mut h, dg::OFFER_AGAIN, true, 1);
    assert!(h.state.quest_log.has_key(dg::ASTROLABE));
    assert_eq!(gil(&h), before - 10_000);
    assert_eq!(said(&h, dg::GOT_ASTROLABE), 1);
    dungeon_gate_actions::examine(h.state.as_mut(), seller);
    assert_eq!(event(&h), Some((seller, dg::SOLD, 0)));
    // Too little gil: a word about it, and nothing is taken.
    h.state.quest_log.spend_key(dg::ASTROLABE);
    let left = gil(&h);
    assert!(left < dg::PRICE);
    dungeon_gate_actions::examine(h.state.as_mut(), seller);
    answer(&mut h, dg::OFFER_AGAIN, true, 1);
    assert!(!h.state.quest_log.has_key(dg::ASTROLABE) && gil(&h) == left);
    assert_eq!(said(&h, dg::NO_GIL), 1);
    // Nobody else sells it.
    assert!(!dungeon_gate_actions::examine(h.state.as_mut(), seller + 1));
}

#[test]
fn both_key_items_are_kept_named_and_listed() {
    use crate::quest_log::{key_item_name, pages, Ledger};
    // A record from before they existed reads, and holds neither.
    let old = Ledger::default().encode();
    let mut ledger = Ledger::decode(&old).unwrap();
    assert!(!ledger.has_key(dg::POUCH) && !ledger.has_key(dg::ASTROLABE));
    assert!(ledger.give_key(dg::POUCH));
    ledger.buy_key(dg::ASTROLABE);
    let kept = Ledger::decode(&ledger.encode()).unwrap();
    assert!(kept.has_key(dg::POUCH) && kept.has_key(dg::ASTROLABE));
    assert_eq!(key_item_name(dg::POUCH), "Pouch of Weighted Stones");
    assert_eq!(key_item_name(dg::ASTROLABE), "Magicked Astrolabe");
    let body = &pages(&kept, |_| 0)[0].body;
    for key in [dg::POUCH, dg::ASTROLABE] {
        assert!(body.contains(&key_item_name(key)), "{body}");
    }
    // And through a checkpoint.
    let (mut h, _) = citadel();
    h.state.quest_log = kept;
    let saved = h.checkpoint();
    let (mut again, _) = citadel();
    again.restore(saved).unwrap();
    assert!(again.state.quest_log.has_key(dg::POUCH));
    assert!(again.state.quest_log.has_key(dg::ASTROLABE));
}
