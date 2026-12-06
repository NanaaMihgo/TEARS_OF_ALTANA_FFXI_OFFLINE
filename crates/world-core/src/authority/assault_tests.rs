//! Assault in the authority: Rytaal's tag, a commander's orders and shop,
//! the armband, the Runic Seal, the mission inside, the Rune of Release,
//! the failure and the settlement.
use super::*;
use crate::assault as asl;
use crate::collision::CollisionWorld;
use crate::warp_network as wn;

const RYTAAL: u32 = 0x0103_209b;
const YAHSRA: u32 = 0x0103_209e;
const WHITEGATE: u16 = 50;
const CAEDARVA: u16 = 79;
const LEUJAOAM: u16 = 69;

/// An area of `zone` on a wide flat floor at the height of `at` (engine
/// frame), a level-`level` campaign character standing beside it.
fn host(zone: u16, at: Vec3, level: u8) -> Authority {
    let spawn = at + Vec3::new(0., 0., 3.);
    let (x, y, z) = (at.x, at.y, at.z);
    let floor = CollisionWorld::new([
        [
            [x - 600., y, z - 600.],
            [x + 600., y, z + 600.],
            [x + 600., y, z - 600.],
        ],
        [
            [x - 600., y, z - 600.],
            [x - 600., y, z + 600.],
            [x + 600., y, z + 600.],
        ],
    ]);
    host_on(zone, floor, spawn, level)
}

/// An area of `zone` on the floor `floor`, a level-`level` campaign
/// character standing at `spawn`.
fn host_on(zone: u16, floor: CollisionWorld, spawn: Vec3, level: u8) -> Authority {
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .unwrap()
        .scene;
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
    let mut h = Authority::new_area(floor, Vec2::new(spawn.x, spawn.z), scene, area).unwrap();
    let mut c = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    for unlock in [
        crate::jobs::Career::unlock_first_limit_break,
        crate::jobs::Career::unlock_mountains,
        crate::jobs::Career::unlock_crests,
        crate::jobs::Career::unlock_clouds,
        crate::jobs::Career::unlock_stars,
    ] {
        unlock(&mut c).unwrap();
    }
    if level > 1 {
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
    }
    h.state.as_mut().career = c;
    assert_eq!(h.state.warp_level(), level);
    h.state.as_mut().wallet = h.state.wallet.prepare();
    h
}

/// Immortal Sentries done: the PSC Wildcat Badge held (rank 1).
fn sentries(h: &mut Authority) {
    let mut aht = crate::mission_line::AhtUrhganProgress::default();
    let mut keys = h.state.key_items;
    let fields = crate::battlefield::Ledger::default();
    while aht.completed() <= crate::mission_line::IMMORTAL_SENTRIES {
        assert!(aht.complete(&mut keys, &fields).unwrap());
    }
    let s = h.state.as_mut();
    s.aht = aht;
    s.key_items = keys;
    assert_eq!(asl::rank(&s.key_items, &s.quest_log), 1);
}

fn whitegate(level: u8) -> Authority {
    let at = crate::lsb_npcs::row(RYTAAL).unwrap();
    host(WHITEGATE, at.position, level)
}

fn shown(h: &Authority) -> Option<(u16, [i32; 8])> {
    match h.state.resident_talk?.show {
        crate::lsb_talk::Show::Event { event, params } => Some((event, params)),
        _ => None,
    }
}

fn answer(h: &mut Authority, event: u16, option: i32) -> bool {
    let zone = h.state.area.as_ref().unwrap().binding().area_ordinal;
    event_answer_actions::answer(h.state.as_mut(), zone, event, true, option, 60)
}

fn arrival(h: &Authority) -> Option<wn::Point> {
    h.state
        .warp_request
        .filter(|r| r.key.network == wn::Network::Assault)
        .and_then(|r| wn::destination(r.key))
        .map(|d| d.arrival)
}

fn lines(h: &Authority) -> Vec<asl::Event> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::Assault(a) => Some(a),
            _ => None,
        })
        .collect()
}

/// Rytaal stays closed below level 50 or before Immortal Sentries; then
/// his menu issues the tag (answer 1); Yahsra's menu refuses a mission the
/// engine does not carry and gives Leujaoam Cleansing's orders and map
/// for the tag; Rytaal's answer 2 gives the mission up and the tag back.
#[test]
fn rytaal_issues_the_tag_and_yahsra_the_orders() {
    let mut h = whitegate(49);
    sentries(&mut h);
    assert!(assault_actions::talk(h.state.as_mut(), RYTAAL));
    assert_eq!(shown(&h).map(|s| s.0), Some(270));
    assert!(h.state.event_answer.is_none());
    let mut h = whitegate(50);
    assert!(assault_actions::talk(h.state.as_mut(), RYTAAL));
    assert_eq!(shown(&h).map(|s| s.0), Some(270));
    // A commander answers only a ranked mercenary (event + 6).
    assert!(assault_actions::talk(h.state.as_mut(), YAHSRA));
    assert_eq!(shown(&h).map(|s| s.0), Some(279));
    assert!(h.state.event_answer.is_none());
    sentries(&mut h);
    assert!(assault_actions::talk(h.state.as_mut(), RYTAAL));
    assert_eq!(shown(&h), Some((268, [2, 3, 0, 0, 0, 1, 0, 0])));
    assert!(answer(&mut h, 268, 1));
    assert!(h.state.quest_log.has_key(asl::ID_TAG));
    // Yahsra: rank 1, the tag held, no points, no mission.
    assert!(assault_actions::talk(h.state.as_mut(), YAHSRA));
    assert_eq!(shown(&h), Some((273, [1, 1, 0, 0, 0, 0, 0, 0])));
    // Escort Professor Chanoix (3) asks rank 3: the tag is kept.
    assert!(answer(&mut h, 273, 1 | 3 << 4));
    assert!(h.state.quest_log.has_key(asl::ID_TAG));
    assert_eq!(h.state.assault.mission(), 0);
    assert_eq!(lines(&h).last(), Some(&asl::Event::Rank));
    // A mission of another area is refused outright.
    assert!(assault_actions::talk(h.state.as_mut(), YAHSRA));
    assert!(answer(&mut h, 273, 1 | 11 << 4));
    assert_eq!(h.state.assault.mission(), 0);
    // Leujaoam Cleansing (1): the orders and map for the tag.
    assert!(assault_actions::talk(h.state.as_mut(), YAHSRA));
    assert!(answer(&mut h, 273, 1 | 1 << 4));
    assert!(!h.state.quest_log.has_key(asl::ID_TAG));
    assert!(h.state.quest_log.has_key(762) && h.state.quest_log.has_key(1866));
    assert_eq!(h.state.assault.mission(), 1);
    // Rytaal's menu shows the mission; answer 2 gives it up.
    assert!(assault_actions::talk(h.state.as_mut(), RYTAAL));
    assert_eq!(shown(&h), Some((268, [2, 3, 1, 0, 0, 1, 0, 0])));
    assert!(answer(&mut h, 268, 2));
    assert!(!h.state.quest_log.has_key(762));
    assert!(h.state.quest_log.has_key(asl::ID_TAG));
    assert_eq!(h.state.assault.mission(), 0);
    // A second tag is not issued while one is held.
    assert!(assault_actions::talk(h.state.as_mut(), RYTAAL));
    assert!(answer(&mut h, 268, 1));
    assert_eq!(
        lines(&h)
            .iter()
            .filter(|e| **e == asl::Event::TagIssued)
            .count(),
        2
    );
}

/// The Assault point shop: Ovjang's cipher (row 12), the Stoic Earring
/// (row 1) and the Yigit Bulawa (row 6) bought with the area's points;
/// without enough points nothing changes.
#[test]
fn a_commander_sells_for_assault_points() {
    use crate::inventory::Item;
    let mut h = whitegate(50);
    sentries(&mut h);
    let cipher = asl::ware(0, 12).unwrap();
    assert_eq!((cipher.item, cipher.price), (10121, 3000));
    assert!(assault_actions::talk(h.state.as_mut(), YAHSRA));
    assert!(answer(&mut h, 273, 2 | 12 << 14));
    assert_eq!(h.state.inventory.count(Item::CipherOvjang), 0);
    assert_eq!(lines(&h).last(), Some(&asl::Event::ShopPoints));
    h.state.as_mut().assault.credit(0, 3500);
    assert!(assault_actions::talk(h.state.as_mut(), YAHSRA));
    assert_eq!(shown(&h).unwrap().1[2], 3500);
    assert!(answer(&mut h, 273, 2 | 12 << 14));
    assert_eq!(h.state.inventory.count(Item::CipherOvjang), 1);
    assert_eq!(h.state.assault.points(0), 500);
    // The Stoic Earring (row 1, 3,000 points): kept gear, bought.
    h.state.as_mut().assault.credit(0, 2500);
    assert!(assault_actions::talk(h.state.as_mut(), YAHSRA));
    assert!(answer(&mut h, 273, 2 | 1 << 14));
    assert_eq!(h.state.inventory.count(Item::StoicEarring), 1);
    assert_eq!(h.state.assault.points(0), 0);
    // A weapon (the Yigit Bulawa, row 6, 10,000 points): kept gear with
    // its weapon numbers, bought.
    h.state.as_mut().assault.credit(0, 10000);
    assert!(assault_actions::talk(h.state.as_mut(), YAHSRA));
    assert!(answer(&mut h, 273, 2 | 6 << 14));
    assert_eq!(h.state.inventory.count(Item::YigitBulawa), 1);
    assert_eq!(h.state.assault.points(0), 0);
    assert!(crate::equipment::definition(Item::YigitBulawa).is_some());
    // Every ware of every commander is now an item the engine carries.
    for w in &asl::tables().shop {
        assert!(crate::treasure::carried(w.item), "{}", w.item);
    }
    // Another area's points do not pay here.
    let mut h = whitegate(50);
    sentries(&mut h);
    h.state.as_mut().assault.credit(1, 3500);
    assert!(assault_actions::talk(h.state.as_mut(), YAHSRA));
    assert!(answer(&mut h, 273, 2 | 13 << 14));
    assert_eq!(h.state.assault.points(1), 3500);
    assert_eq!(h.state.inventory.count(Item::CipherMnejing), 0);
}

/// A character holding Leujaoam Cleansing's orders, beside the Azouph
/// Isle staging point.
fn staging(level: u8) -> (Authority, &'static asl::Staging) {
    let s = asl::staging(0).unwrap();
    let mut h = host(CAEDARVA, s.seal_at, level);
    sentries(&mut h);
    let st = h.state.as_mut();
    st.quest_log.give_key(762);
    st.quest_log.give_key(1866);
    st.assault.take(1);
    (h, s)
}

/// Nareema hands over the armband to a holder of the orders; the Runic
/// Seal then carries a character of level 50 into Leujaoam Sanctum, the
/// armband spent and the mission begun.
#[test]
fn the_armband_and_the_seal_open_the_mission() {
    let (mut h, s) = staging(50);
    assert!(h.state.npcs.iter().any(|n| n.id == s.seal));
    assert!(h.state.npcs.iter().any(|n| n.id == s.giver));
    // Without the armband the seal does nothing.
    assert!(assault_actions::talk(h.state.as_mut(), s.seal));
    assert!(h.state.warp_request.is_none() && h.state.assault_run.is_none());
    assert!(assault_actions::talk(h.state.as_mut(), s.giver));
    assert!(h.state.quest_log.has_key(asl::ARMBAND));
    // A second armband is not handed over.
    assert!(assault_actions::talk(h.state.as_mut(), s.giver));
    assert_eq!(
        lines(&h)
            .iter()
            .filter(|e| **e == asl::Event::ArmbandIssued)
            .count(),
        1
    );
    assert!(assault_actions::talk(h.state.as_mut(), s.seal));
    let m = asl::mission(1).unwrap();
    assert_eq!(arrival(&h), Some(m.start));
    assert!(!h.state.quest_log.has_key(asl::ARMBAND));
    assert!(h.state.assault.entered() && h.state.assault.leader());
    assert_eq!(h.state.assault_run.map(|r| r.mission), Some(1));
    // The entry waits for its passage.
    assault_actions::tick(h.state.as_mut());
    assert!(h.state.assault_run.is_some());
    // Below the mission's level the seal refuses.
    let (mut low, s) = staging(49);
    low.state.as_mut().quest_log.give_key(asl::ARMBAND);
    assert!(assault_actions::talk(low.state.as_mut(), s.seal));
    assert!(low.state.warp_request.is_none());
    assert!(!low.state.assault.entered());
}

/// Inside: the worms stand while the mission runs; the fourteenth defeat
/// unlocks the Rune of Release, which pays 1,650 points (leader, first
/// time) and carries the character out; Rytaal then settles it as done.
#[test]
fn the_objective_unlocks_the_rune_and_pays() {
    let m = asl::mission(1).unwrap();
    let mut h = host(LEUJAOAM, m.rune_at, 50);
    sentries(&mut h);
    assert!(h.state.npcs.iter().any(|n| n.id == m.rune));
    let st = h.state.as_mut();
    st.quest_log.give_key(762);
    st.assault.take(1);
    st.assault.enter();
    st.assault_run = Some(asl::Run::open(1));
    for o in &m.mobs {
        assert!(assault_actions::up(&h.state, o.id));
    }
    // The rune is sealed before the objective.
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert!(h.state.warp_request.is_none());
    for o in &m.mobs[..13] {
        assert!(assault_actions::defeated(h.state.as_mut(), o.id));
        assert!(!assault_actions::up(&h.state, o.id));
    }
    assert!(!h.state.assault_run.unwrap().done);
    assert!(assault_actions::defeated(h.state.as_mut(), m.mobs[13].id));
    assert!(h.state.assault_run.unwrap().done);
    assert_eq!(lines(&h).last(), Some(&asl::Event::Unlocked(1)));
    // The clock no longer fails a met objective.
    for _ in 0..10 {
        assault_actions::tick(h.state.as_mut());
    }
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
    assert_eq!(h.state.assault.points(0), 1650);
    assert!(h.state.assault.complete() && !h.state.assault.entered());
    assert!(h.state.assault_run.is_none());
    assert!(lines(&h).contains(&asl::Event::Points(1650)));

    // Back at Rytaal: the mission is settled as done, the orders and map
    // taken back.
    let mut w = whitegate(50);
    sentries(&mut w);
    let ws = w.state.as_mut();
    ws.assault = h.state.assault;
    ws.quest_log.give_key(762);
    ws.quest_log.give_key(1866);
    assert!(assault_actions::talk(w.state.as_mut(), RYTAAL));
    assert!(w.state.assault.completed(1) && w.state.assault.mission() == 0);
    assert!(!w.state.quest_log.has_key(762) && !w.state.quest_log.has_key(1866));
    assert_eq!(lines(&w).last(), Some(&asl::Event::Settled(true)));
}

/// The time limit fails the mission: 100 points and out; Rytaal settles it
/// as failed. A character in Leujaoam Sanctum without a mission is sent
/// out.
#[test]
fn the_time_limit_fails_and_a_stray_is_sent_out() {
    let m = asl::mission(1).unwrap();
    let mut h = host(LEUJAOAM, m.start.position, 50);
    let st = h.state.as_mut();
    st.assault.take(1);
    st.assault.enter();
    st.assault_run = Some(asl::Run::open(1));
    for _ in 0..m.limit() {
        assault_actions::tick(h.state.as_mut());
    }
    assert_eq!(arrival(&h), Some(m.exit));
    assert!(h.state.assault.failed() && !h.state.assault.entered());
    assert_eq!(h.state.assault.points(0), asl::FAILURE_POINTS);
    assert!(h.state.assault_run.is_none());
    let seen = lines(&h);
    assert!(seen.contains(&asl::Event::Remaining(600)));
    assert!(seen.contains(&asl::Event::Failed));
    assert!(!assault_actions::up(&h.state, m.mobs[0].id));

    let mut stray = host(LEUJAOAM, m.start.position, 50);
    assault_actions::tick(stray.state.as_mut());
    assert_eq!(arrival(&stray), Some(m.exit));
}

/// The staging point's armband giver (a quest point already), its Runic
/// Seal and the Rune of Release resolve as session objects.
#[test]
fn the_markers_resolve_their_presentation() {
    use crate::session_actors::{presentation_kind, SessionKind};
    let s = asl::staging(0).unwrap();
    let h = host(CAEDARVA, s.seal_at, 50);
    let area = h.state.area.as_deref();
    assert_eq!(presentation_kind(area, s.giver), Some(SessionKind::Object));
    assert_eq!(presentation_kind(area, s.seal), Some(SessionKind::Object));
    let m = asl::mission(1).unwrap();
    let h = host(LEUJAOAM, m.rune_at, 50);
    assert_eq!(
        presentation_kind(h.state.area.as_deref(), m.rune),
        Some(SessionKind::Object)
    );
}

/// Mission `id` played through: its area's commander refuses it below its
/// rank (the tag kept) and gives its orders at it; its staging point's seal
/// carries a character of its level in; its guards' defeats do not count,
/// the last target's unlocks the rune, which pays its points (leader,
/// first time) and carries the character out.
fn play_mission(id: u8) {
    let m = asl::mission(id).unwrap();
    let area = asl::area_of(id).unwrap();
    let (commander, event) = (area.commander, area.event);
    let level = m.level.max(50);
    let mut w = whitegate(level);
    sentries(&mut w);
    assert!(assault_actions::talk(w.state.as_mut(), RYTAAL));
    assert!(answer(&mut w, 268, 1));
    // Below the mission's rank: refused, the tag kept.
    if m.rank > 1 {
        assert!(assault_actions::talk(w.state.as_mut(), commander));
        assert!(answer(&mut w, event, 1 | i32::from(id) << 4));
        assert_eq!(lines(&w).last(), Some(&asl::Event::Rank));
        assert!(w.state.quest_log.has_key(asl::ID_TAG));
        assert_eq!(w.state.assault.mission(), 0);
        // The badge of its rank (a promotion's).
        let st = w.state.as_mut();
        st.quest_log.give_key(asl::BADGES[usize::from(m.rank) - 2]);
        assert_eq!(asl::rank(&st.key_items, &st.quest_log), m.rank);
    }
    assert!(assault_actions::talk(w.state.as_mut(), commander));
    assert_eq!(shown(&w).unwrap().1[0], i32::from(m.rank));
    assert!(answer(&mut w, event, 1 | i32::from(id) << 4));
    assert_eq!(w.state.assault.mission(), id);
    assert!(w.state.quest_log.has_key(area.orders));

    // The staging point: the armband, then the seal.
    let s = asl::staging(m.area).unwrap();
    let mut c = host(s.zone, s.seal_at, level);
    sentries(&mut c);
    let st = c.state.as_mut();
    st.quest_log = w.state.quest_log;
    st.assault = w.state.assault;
    assert!(assault_actions::talk(c.state.as_mut(), s.giver));
    assert!(assault_actions::talk(c.state.as_mut(), s.seal));
    assert_eq!(arrival(&c), Some(m.start));
    assert_eq!(c.state.assault_run.map(|r| r.mission), Some(id));

    // Inside.
    let mut h = host(m.zone, m.rune_at, level);
    let st = h.state.as_mut();
    st.assault = c.state.assault;
    st.assault_run = c.state.assault_run;
    // Every monster stands but the pets (their masters call them) and the
    // forms (their formers become them).
    let called = |o: &&asl::Mob| matches!(o.role, asl::Role::Pet | asl::Role::Form);
    for o in &m.mobs {
        assert_eq!(
            assault_actions::up(&h.state, o.id),
            !called(&o),
            "{:#010x}",
            o.id
        );
    }
    // Another mission's monsters do not stand.
    let other = asl::tables().missions.iter().find(|o| o.id != id).unwrap();
    assert_ne!(other.mobs[0].id, m.mobs[0].id);
    assert!(!assault_actions::up(&h.state, other.mobs[0].id));
    // A disguise mission's target is the look-alike drawn for the run.
    let drawn = h.state.assault_run.unwrap().disguise();
    let (targets, guards): (Vec<_>, Vec<_>) = m
        .mobs
        .iter()
        .filter(|o| !called(o))
        .partition(|o| o.role.counts() || Some(o.id) == drawn);
    for o in &guards {
        assert!(assault_actions::defeated(h.state.as_mut(), o.id));
    }
    let need = usize::from(m.progress);
    for o in &targets[..need - 1] {
        assert!(assault_actions::defeated(h.state.as_mut(), o.id));
    }
    assert!(!h.state.assault_run.unwrap().done);
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert!(h.state.warp_request.is_none());
    assert!(assault_actions::defeated(
        h.state.as_mut(),
        targets[need - 1].id
    ));
    assert!(h.state.assault_run.unwrap().done);
    assert_eq!(lines(&h).last(), Some(&asl::Event::Unlocked(id)));
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
    let points = asl::completion_points(m.points, true, true);
    assert_eq!(h.state.assault.points(m.area), points);
    assert!(h.state.assault.complete());
}

/// Naja Salaheem's Private First Class promotion: nothing below a
/// promotion count of 25; then an Imp Wing asked for; held, it is taken for
/// the PFC Wildcat Badge (rank 2) and the count starts again.
#[test]
fn naja_promotes_a_private_first_class_for_an_imp_wing() {
    let naja = crate::toau_missions::NAJA_SALAHEEM;
    let mut h = whitegate(50);
    sentries(&mut h);
    assert!(!assault_actions::talk(h.state.as_mut(), naja));
    // 21 completions: the first counts 5, each again 1.
    let mut r = h.state.assault;
    for n in 0..21 {
        r.take(1);
        r.enter();
        r.finish(0, 0);
        assert!(r.settle());
        if n == 19 {
            assert_eq!(r.promotion(), 24);
            h.state.as_mut().assault = r;
            assert!(!assault_actions::talk(h.state.as_mut(), naja));
        }
    }
    assert_eq!(r.promotion(), asl::PROMOTION);
    h.state.as_mut().assault = r;
    assert!(assault_actions::talk(h.state.as_mut(), naja));
    assert_eq!(lines(&h).last(), Some(&asl::Event::PromotionTest));
    let st = h.state.as_mut();
    assert_eq!(asl::rank(&st.key_items, &st.quest_log), 1);
    assert!(st.fish_give(asl::IMP_WING, 2));
    assert!(assault_actions::talk(h.state.as_mut(), naja));
    assert_eq!(lines(&h).last(), Some(&asl::Event::Promoted(2)));
    let st = h.state.as_mut();
    assert_eq!(asl::rank(&st.key_items, &st.quest_log), 2);
    assert!(st.quest_log.has_key(asl::BADGES[0]));
    assert_eq!(st.fish_held(asl::IMP_WING), 1);
    assert_eq!(st.assault.promotion(), 0);
    // A Private First Class is not tested again here.
    assert!(!assault_actions::talk(h.state.as_mut(), naja));
    assert_eq!(
        asl::Event::Promoted(2).line(),
        "You have been promoted to Private First Class."
    );
}

/// Leujaoam Cleansing through the same flow (rank 1).
#[test]
fn leujaoam_cleansing_is_played() {
    play_mission(1);
}

/// Shanarha Grass Conservation (rank 4): all 20 Conies.
#[test]
fn shanarha_grass_conservation_is_played() {
    play_mission(4);
}

/// Imperial Code (rank 8): Saizo, Oko and Danzo; the Kusa and Kudagitsune
/// do not count.
#[test]
fn imperial_code_is_played() {
    play_mission(8);
}

/// Bloody Rondo (rank 10): Count Dracula.
#[test]
fn bloody_rondo_is_played() {
    play_mission(10);
}

/// Azure Experiments (rank 7): the ten Lamiae, placed by the table's rule
/// over the Imps' and the Conies' quarters, all targets; it starts and ends
/// as the other Leujaoam missions.
#[test]
fn azure_experiments_is_played() {
    let m = asl::mission(7).unwrap();
    assert!(!m.held);
    assert_eq!(
        (m.rank, m.level, m.minutes, m.points, m.progress),
        (7, 70, 30, 1000, 10)
    );
    assert!(m.mobs.iter().all(|o| o.role == asl::Role::Target));
    assert!(m.mobs.iter().all(|o| o.at.iter().all(|v| v.is_finite())));
    assert_eq!(m.start.position, asl::mission(1).unwrap().start.position);
    play_mission(7);
}

/// Azure Experiments failed by its time limit with one Lamia left: 100
/// points, and out.
#[test]
fn azure_experiments_fails_in_time() {
    let m = asl::mission(7).unwrap();
    let mut h = inside(7);
    for o in &m.mobs[1..] {
        assert!(assault_actions::defeated(h.state.as_mut(), o.id));
    }
    assert!(!h.state.assault_run.unwrap().done);
    for _ in 0..m.limit() {
        assault_actions::tick(h.state.as_mut());
    }
    assert_eq!(arrival(&h), Some(m.exit));
    assert!(h.state.assault.failed() && !h.state.assault.complete());
    assert_eq!(h.state.assault.points(m.area), asl::FAILURE_POINTS);
    assert!(lines(&h).contains(&asl::Event::Failed));
}

/// Excavation Duty (Lebros Cavern, rank 1): the five Brittle Rocks; the
/// Qiqirns and Volcanic Bombs do not count. Famad gives the orders, Waudeen
/// the armband, the Halvung Staging Point's seal leads in.
#[test]
fn excavation_duty_is_played() {
    play_mission(21);
}

/// Preemptive Strike (the Mamool Ja Training Grounds, rank 2): the 13
/// Mamool Ja Executioners; the Puk Executioners do not count. Its Rune of
/// Release stands where LandSandBoat's instance script puts it (I-8), in
/// the sunken hall with them.
#[test]
fn preemptive_strike_is_played() {
    let m = asl::mission(12).unwrap();
    assert!(!m.held);
    assert_eq!((m.progress, m.square().as_deref()), (13, Some("I-8")));
    play_mission(12);
}

/// Preemptive Strike failed by its time limit with one Executioner left:
/// 100 points, and out.
#[test]
fn preemptive_strike_fails_in_time() {
    let m = asl::mission(12).unwrap();
    let mut h = inside(12);
    let targets: Vec<u32> = m
        .mobs
        .iter()
        .filter(|o| o.role.counts())
        .map(|o| o.id)
        .collect();
    for id in &targets[1..] {
        assert!(assault_actions::defeated(h.state.as_mut(), *id));
    }
    assert!(!h.state.assault_run.unwrap().done);
    for _ in 0..m.limit() {
        assault_actions::tick(h.state.as_mut());
    }
    assert_eq!(arrival(&h), Some(m.exit));
    assert!(h.state.assault.failed() && !h.state.assault.complete());
    assert_eq!(h.state.assault.points(m.area), asl::FAILURE_POINTS);
    assert!(lines(&h).contains(&asl::Event::Failed));
}

/// Promotion: Captain (BG-Wiki; LandSandBoat has no script): a First
/// Lieutenant who has completed every Assault mission and the story's
/// mission 48 is promoted by Abquhbah's scene (Whitegate's second table,
/// 5086); the promotion count is not asked. It gives the Captain Wildcat
/// Badge and takes the First Lieutenant's.
#[test]
fn the_captain_promotion_takes_every_mission_and_the_story() {
    use crate::quest_log as ql;
    let chain = ql::chain(6, 99).unwrap();
    assert!(chain.promotion);
    assert_eq!(chain.key_item, Some(asl::CAPTAIN_BADGE));
    assert_eq!(chain.steps.len(), 1);
    let step = &chain.steps[0];
    assert_eq!((step.event, step.table), (Some(5086), Some(1000)));
    let (actor, at) = target(step);
    let mut w = whitegate(75);
    sentries(&mut w);
    let badge = asl::BADGES[asl::BADGES.len() - 2];
    w.state.as_mut().quest_log.give_key(badge);
    earn_promotion(&mut w);
    let mut h = host(step.zone, at, 75);
    let st = h.state.as_mut();
    st.quest_log = w.state.quest_log;
    st.assault = w.state.assault;
    st.key_items = w.state.key_items;
    st.aht = w.state.aht;
    assert_eq!(asl::rank(&st.key_items, &st.quest_log), 10);
    // A First Lieutenant with the count, but not every mission: nothing.
    assert!(!quest_log_actions::talk(h.state.as_mut(), actor));
    // Every mission completed, the story short of mission 48: nothing.
    let mut r = h.state.assault;
    for m in &asl::tables().missions {
        r.take(m.id);
        r.enter();
        r.finish(m.area, 0);
        assert!(r.settle());
    }
    h.state.as_mut().assault = r;
    assert!(!quest_log_actions::talk(h.state.as_mut(), actor));
    assert_eq!(h.state.quest_log.status(6, 99), ql::Status::Available);
    // The story finished (its record read as a save holds it): Abquhbah's
    // scene promotes.
    let mut bytes = h.state.aht.encode().unwrap();
    bytes[8] = crate::mission_line::AHT_URHGAN.len() as u8;
    let aht = crate::mission_line::AhtUrhganProgress::decode(&bytes).unwrap();
    assert!(aht.finished());
    h.state.as_mut().aht = aht;
    assert!(quest_log_actions::talk(h.state.as_mut(), actor));
    assert_eq!(
        h.state.resident_talk.unwrap().show,
        crate::lsb_talk::Show::TableEvent {
            table: 1000,
            event: 5086,
            params: step.params
        }
    );
    let st = &h.state;
    assert_eq!(st.quest_log.status(6, 99), ql::Status::Completed);
    assert_eq!(asl::rank(&st.key_items, &st.quest_log), asl::RANKS);
    assert!(st.quest_log.has_key(asl::CAPTAIN_BADGE));
    assert!(!st.quest_log.has_key(badge));
    assert!(lines(&h).contains(&asl::Event::Promoted(asl::RANKS)));
}

/// Every one of the 50 missions is described and offered (the commanders'
/// refusal of a mission not carried is left for a `held` row).
#[test]
fn every_mission_is_carried() {
    for id in 1..=50u8 {
        let m = asl::mission(id).unwrap_or_else(|| panic!("mission {id}"));
        assert!(!m.held, "mission {id}");
        assert_eq!(asl::area_of(id).unwrap().index, m.area);
    }
    assert!(asl::mission(51).is_none());
}

/// Lamia No.13 (Ilrusi Atoll, rank 2): Lamia No.13; her three Fallen do
/// not count. Bhoy Yhupplo gives the orders to a Private First Class,
/// Meyaada the armband, the Ilrusi Atoll Staging Point's seal leads in.
#[test]
fn lamia_no_13_is_played() {
    play_mission(42);
}

/// Requiem (Periqia, rank 2): all 18 undead count. Lageegee gives the
/// orders to a Private First Class, Nahshib the armband, the Dvucca Isle
/// Staging Point's seal (the chapter-five passage's seal too) leads in.
#[test]
fn requiem_is_played() {
    play_mission(32);
}

/// Troll Fugitives (Lebros Cavern, rank 3): all 15 Broken Troll Soldiers.
/// Famad gives the orders to a Superior Private, Waudeen the armband.
#[test]
fn troll_fugitives_is_played() {
    let m = asl::mission(23).unwrap();
    assert_eq!((m.rank, m.level, m.points, m.progress), (3, 70, 1000, 15));
    assert_eq!(m.mobs.len(), 15);
    play_mission(23);
}

/// Wamoura Farm Raid (Lebros Cavern, rank 7): 15 of the 17 Ranch
/// Wamouracampa (LandSandBoat's required progress).
#[test]
fn wamoura_farm_raid_is_played() {
    let m = asl::mission(27).unwrap();
    assert_eq!((m.rank, m.level, m.points, m.progress), (7, 70, 1166, 15));
    // 17 Wamouracampa and the four Wamoura they may become.
    assert_eq!(m.mobs.len(), 21);
    play_mission(27);
}

/// Extermination (Ilrusi Atoll, rank 3): all 20 Carrion monsters. Bhoy
/// Yhupplo gives the orders, Meyaada the armband.
#[test]
fn extermination_is_played() {
    let m = asl::mission(43).unwrap();
    assert_eq!((m.rank, m.level, m.points, m.progress), (3, 70, 1100, 20));
    assert_eq!(m.mobs.len(), 20);
    play_mission(43);
}

/// Sagelord Elimination (the Training Grounds, rank 3): Sagelord Molaal
/// Ja; his 14 Mamool Ja Trainees stand as guards. Isdebaaq gives the
/// orders, Daswil the armband; the start is the table rule's (its own
/// entrance row), the rune stands there.
#[test]
fn sagelord_elimination_is_played() {
    let m = asl::mission(13).unwrap();
    let own = asl::tables()
        .entrances
        .iter()
        .find(|e| e.mission == 13)
        .unwrap();
    assert_eq!(m.start, own.at);
    assert_eq!(m.rune_at, m.start.position);
    play_mission(13);
}

/// Marids in the Mist (the Training Grounds, rank 8): all 8 Marids
/// defeated (BG-Wiki's points for killing them, 266); the Mamool Ja
/// Breeders, Mahouts and Farriers stand as guards.
#[test]
fn marids_in_the_mist_is_played() {
    let m = asl::mission(18).unwrap();
    assert!(m
        .mobs
        .iter()
        .filter(|o| o.role.counts())
        .all(|o| o.name == "Marid"));
    play_mission(18);
}

/// The Susanoo Shuffle (the Training Grounds, rank 10): Orochi.
#[test]
fn the_susanoo_shuffle_is_played() {
    assert_eq!(asl::mission(20).unwrap().mobs[0].name, "Orochi");
    play_mission(20);
}

/// Better Than One (Lebros Cavern, rank 10): Black Shuck.
#[test]
fn better_than_one_is_played() {
    assert_eq!(asl::mission(30).unwrap().mobs[0].name, "Black Shuck");
    play_mission(30);
}

/// Shooting Down the Baron (Periqia, rank 4, 15 minutes): the Black Baron;
/// five Periqia Pugils stand as guards.
#[test]
fn shooting_down_the_baron_is_played() {
    let m = asl::mission(34).unwrap();
    assert_eq!(m.limit(), 15 * 60 * 60);
    play_mission(34);
}

/// Stop the Bloodshed (Periqia, rank 6): all 35 Augmented Chigoes; the
/// three Chigoe Breeders stand as guards.
#[test]
fn stop_the_bloodshed_is_played() {
    let m = asl::mission(36).unwrap();
    assert_eq!(m.progress, 35);
    play_mission(36);
}

/// The Price is Right (Periqia, rank 10): King Goldemar, from the
/// entrance LandSandBoat's spawn file names.
#[test]
fn the_price_is_right_is_played() {
    assert_eq!(asl::mission(40).unwrap().mobs[0].name, "King Goldemar");
    play_mission(40);
}

/// Bellerophon's Bliss (Ilrusi Atoll, rank 10): Khimaira 14X; Martial
/// Maestro Megomak stands as a guard.
#[test]
fn bellerophons_bliss_is_played() {
    assert_eq!(asl::mission(50).unwrap().mobs[0].name, "Khimaira 14X");
    play_mission(50);
}

/// Siegemaster Assassination (Lebros Cavern, rank 5): eight Old Trolls,
/// placed by the table's rule; the one drawn for the run is Borgerlur in
/// disguise, whose fall alone meets the objective (the others' count for
/// nothing).
#[test]
fn siegemaster_assassination_is_played() {
    let m = asl::mission(25).unwrap();
    assert!(!m.held);
    assert_eq!(
        (m.rank, m.level, m.minutes, m.points, m.progress),
        (5, 70, 30, 1100, 1)
    );
    assert!(m.mobs.iter().all(|o| o.role == asl::Role::Disguised));
    play_mission(25);
}

/// Siegemaster Assassination failed by its time limit: every look-alike but
/// Borgerlur felled, and the clock runs out: 100 points, and out.
#[test]
fn siegemaster_assassination_fails_in_time() {
    let m = asl::mission(25).unwrap();
    let mut h = inside(25);
    let drawn = h.state.assault_run.unwrap().disguise().unwrap();
    for o in m.mobs.iter().filter(|o| o.id != drawn) {
        assert!(assault_actions::defeated(h.state.as_mut(), o.id));
    }
    assert!(!h.state.assault_run.unwrap().done);
    assert!(assault_actions::up(&h.state, drawn));
    for _ in 0..m.limit() {
        assault_actions::tick(h.state.as_mut());
    }
    assert_eq!(arrival(&h), Some(m.exit));
    assert!(h.state.assault.failed() && !h.state.assault.complete());
    assert_eq!(h.state.assault.points(m.area), asl::FAILURE_POINTS);
    assert!(lines(&h).contains(&asl::Event::Failed));
}

/// Golden Salvage (Ilrusi Atoll, rank 1): the closed Cursed Chests stand as
/// objects and the Percipient Fish as guards; a chest that is not the drawn
/// one wakes (its object leaves, the monster stands, its fall counts for
/// nothing); the drawn one meets the objective and stays, and the rune pays
/// and carries the character out.
#[test]
fn golden_salvage_is_played() {
    let id = 41;
    let m = asl::mission(id).unwrap();
    assert_eq!((m.rank, m.level, m.minutes, m.points), (1, 60, 30, 1100));
    let chests: Vec<_> = m
        .mobs
        .iter()
        .filter(|o| o.role == asl::Role::Mimic)
        .collect();
    assert_eq!(chests.len(), 12);
    let mut h = inside(id);
    let mut run = h.state.assault_run.unwrap();
    assert!(usize::from(run.vein) < chests.len());
    // The test's flat floor bears the chests within 3 m of the start's
    // height (the 2nd, 4th, 6th and 7th); the figurehead lies in the 4th.
    run.vein = 3;
    h.state.as_mut().assault_run = Some(run);
    assault_actions::arrive(h.state.as_mut());
    let (wrong, drawn) = (chests[1].id, chests[3].id);
    for o in &m.mobs {
        let chest = o.role == asl::Role::Mimic;
        assert_eq!(
            assault_actions::up(&h.state, o.id),
            !chest,
            "{:#010x}",
            o.id
        );
    }
    for c in [wrong, drawn] {
        assert!(h
            .state
            .npcs
            .iter()
            .any(|n| n.id == c && n.name == "Cursed Chest"));
    }
    assert!(!h.state.npcs.iter().any(|n| n.id == chests[0].id));
    // The rune is sealed; a wrong chest wakes.
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert!(h.state.warp_request.is_none());
    assert!(assault_actions::talk(h.state.as_mut(), wrong));
    assert_eq!(lines(&h).last(), Some(&asl::Event::Chest(false)));
    assert!(!h.state.npcs.iter().any(|n| n.id == wrong));
    assert!(assault_actions::up(&h.state, wrong));
    assert!(!h.state.assault_run.unwrap().done);
    // A woken chest is a monster, no object to examine.
    assert!(!assault_actions::talk(h.state.as_mut(), wrong));
    assert!(assault_actions::defeated(h.state.as_mut(), wrong));
    assert!(!h.state.assault_run.unwrap().done);
    // The guards count for nothing.
    for o in m.mobs.iter().filter(|o| o.role == asl::Role::Guard) {
        assert!(assault_actions::defeated(h.state.as_mut(), o.id));
    }
    assert!(!h.state.assault_run.unwrap().done);
    // The drawn chest: the figurehead, and the rune unlocked.
    assert!(assault_actions::talk(h.state.as_mut(), drawn));
    assert!(h.state.assault_run.unwrap().done);
    assert_eq!(lines(&h).last(), Some(&asl::Event::Unlocked(id)));
    assert!(h.state.npcs.iter().any(|n| n.id == drawn));
    assert!(!assault_actions::up(&h.state, drawn));
    // Examined again, it holds nothing more; another chest stays shut.
    assert!(assault_actions::talk(h.state.as_mut(), drawn));
    assert!(assault_actions::talk(h.state.as_mut(), chests[5].id));
    assert!(!assault_actions::up(&h.state, chests[5].id));
    assert_eq!(lines(&h).last(), Some(&asl::Event::Unlocked(id)));
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
    assert_eq!(
        h.state.assault.points(m.area),
        asl::completion_points(m.points, true, true)
    );
    assert!(h.state.assault.complete());
}

/// The promotion count raised to `PROMOTION` by settled completions.
fn earn_promotion(h: &mut Authority) {
    let mut r = h.state.assault;
    while r.promotion() < asl::PROMOTION {
        r.take(1);
        r.enter();
        r.finish(0, 0);
        assert!(r.settle());
    }
    h.state.as_mut().assault = r;
}

/// The engine-frame spot of quest step `step`'s target (a resident or a
/// point).
fn target(step: &crate::quest_log::Step) -> (u32, Vec3) {
    if let Some(r) = crate::lsb_npcs::rows()
        .iter()
        .find(|r| r.zone == step.zone && r.name == step.target)
    {
        return (r.id, r.position);
    }
    let p = crate::quest_log::points()
        .iter()
        .find(|p| p.zone == step.zone && p.name == step.target)
        .unwrap_or_else(|| panic!("{} {}", step.zone, step.target));
    (p.id, Vec3::new(p.at[0], -p.at[1], p.at[2]))
}

/// The promotion tests from Superior Private to First Lieutenant
/// (`content/lsb/quest-chains.tsv`'s `promotion` quests), each played
/// step by step in its areas: a test does not begin below its rank or
/// before the promotion count is 25; its events of Whitegate's second
/// table play from that table; each completion gives the next badge (the
/// rank), takes the one before and starts the count again.
#[test]
fn the_promotion_tests_run_to_first_lieutenant() {
    use crate::quest_log as ql;
    let mut w = whitegate(75);
    sentries(&mut w);
    w.state.as_mut().quest_log.give_key(asl::BADGES[0]);
    let naja = crate::toau_missions::NAJA_SALAHEEM;
    // A Private First Class without the count: nothing begins.
    assert!(!quest_log_actions::talk(w.state.as_mut(), naja));
    let mut carried = w;
    for (n, id) in (91..=98).enumerate() {
        let chain = ql::chain(6, id).unwrap();
        assert!(chain.promotion, "{}", chain.name);
        let rank = n as u8 + 2;
        {
            let st = &carried.state;
            assert_eq!(asl::rank(&st.key_items, &st.quest_log), rank);
        }
        earn_promotion(&mut carried);
        for (i, step) in chain.steps.iter().enumerate() {
            let mut h = if step.arrive {
                host(step.zone, Vec3::ZERO, 75)
            } else {
                host(step.zone, target(step).1, 75)
            };
            let st = h.state.as_mut();
            st.quest_log = carried.state.quest_log;
            st.assault = carried.state.assault;
            st.key_items = carried.state.key_items;
            st.aht = carried.state.aht;
            for (item, count) in &step.trade {
                assert!(st.fish_give(*item, *count), "{item}");
            }
            if step.arrive {
                quest_log_actions::arrive(h.state.as_mut());
            } else {
                let (actor, _) = target(step);
                assert!(
                    quest_log_actions::talk(h.state.as_mut(), actor),
                    "{} step {i} at {}",
                    chain.name,
                    step.target
                );
                if let Some(event) = step.event {
                    let show = h.state.resident_talk.unwrap().show;
                    match step.table {
                        Some(table) => assert_eq!(
                            show,
                            crate::lsb_talk::Show::TableEvent {
                                table,
                                event,
                                params: step.params
                            }
                        ),
                        None => assert!(matches!(
                            show,
                            crate::lsb_talk::Show::Event { event: e, .. } if e == event
                        )),
                    }
                }
            }
            assert_eq!(
                h.state.quest_log.steps_done(chain),
                (i + 1) % chain.steps.len(),
                "{} step {i}",
                chain.name
            );
            for (item, _) in &step.trade {
                assert_eq!(h.state.fish_held(*item), 0, "{item} taken");
            }
            carried = h;
        }
        let st = &carried.state;
        assert_eq!(st.quest_log.status(6, id), ql::Status::Completed);
        assert_eq!(asl::rank(&st.key_items, &st.quest_log), rank + 1);
        assert!(!st.quest_log.has_key(asl::BADGES[n]), "{}", chain.name);
        assert_eq!(st.assault.promotion(), 0);
        assert!(lines(&carried).contains(&asl::Event::Promoted(rank + 1)));
        // Not begun again, nor the next without the count.
        let mut back = whitegate(75);
        let bs = back.state.as_mut();
        bs.quest_log = carried.state.quest_log;
        bs.assault = carried.state.assault;
        bs.key_items = carried.state.key_items;
        if let Some(next) = ql::chain(6, id + 1) {
            let (actor, _) = target(&next.steps[0]);
            assert!(!quest_log_actions::talk(back.state.as_mut(), actor));
            assert_eq!(
                back.state.quest_log.status(6, id + 1),
                ql::Status::Available
            );
        }
    }
    assert_eq!(
        asl::rank(&carried.state.key_items, &carried.state.quest_log),
        10
    );
    // Chief Sergeant's Imperial Mythril Piece was paid along the way and
    // then handed over at the academy; the titles are earned.
    assert!(carried.state.titles.earned().any(|t| t == 519));
}

/// Periqia's Runic Seal and Rune of Release are also the chapter-five
/// stand-in's devices: Assault answers the seal only with a Periqia
/// mission taken and the rune only with one under way (the chapter-five
/// passage answers them otherwise), the mission's rune stands at its place
/// on arrival, and a character who came by the chapter-five passage is
/// not sent out of Periqia.
#[test]
fn periqia_is_shared_with_the_chapter_five_passage() {
    let s = asl::staging(3).unwrap();
    assert_eq!(s.seal, crate::toau_chapter_five::DEVICES[0].id);
    let m = asl::mission(32).unwrap();
    assert_eq!(m.rune, crate::toau_chapter_five::DEVICES[1].id);
    let mut c = host(CAEDARVA, s.seal_at, 75);
    sentries(&mut c);
    // The seal stands at the Dvucca Isle Staging Point (the Assault's
    // marker); without orders Assault leaves it to the passage.
    let seal = c.state.npcs.iter().find(|n| n.id == s.seal).unwrap();
    assert!(seal.position.distance(s.seal_at) < 3.);
    assert!(!assault_actions::claims(&c.state, s.seal));
    assert!(!assault_actions::talk(c.state.as_mut(), s.seal));
    // Leujaoam's orders do not claim it either.
    c.state.as_mut().assault.take(1);
    assert!(!assault_actions::claims(&c.state, s.seal));
    c.state.as_mut().assault.take(32);
    assert!(assault_actions::claims(&c.state, s.seal));
    assert!(assault_actions::talk(c.state.as_mut(), s.seal));

    // In Periqia without a mission: no Assault rune, the rune is the
    // passage's, and the character stays.
    let periqia = crate::landscapes::PERIQIA;
    let mut p = host(periqia, m.rune_at, 75);
    assert!(!p.state.npcs.iter().any(|n| n.id == m.rune));
    assert!(!assault_actions::talk(p.state.as_mut(), m.rune));
    p.state.as_mut().toau_chapter_five = true;
    assault_actions::tick(p.state.as_mut());
    assert!(p.state.warp_request.is_none());
    // Without the passage a stray is sent out to Caedarva Mire.
    p.state.as_mut().toau_chapter_five = false;
    assault_actions::tick(p.state.as_mut());
    assert_eq!(arrival(&p), Some(m.exit));

    // With Requiem under way the rune stands at its place and is Assault's.
    let mut r = host(periqia, m.rune_at, 75);
    let st = r.state.as_mut();
    st.assault.take(32);
    st.assault.enter();
    st.assault_run = Some(asl::Run::open(32));
    assault_actions::arrive(r.state.as_mut());
    let rune = r.state.npcs.iter().find(|n| n.id == m.rune).unwrap();
    assert!(rune.position.distance(m.rune_at) < 1.);
    assert!(assault_actions::claims(&r.state, m.rune));
    assert!(assault_actions::talk(r.state.as_mut(), m.rune));
    assert!(
        r.state.warp_request.is_none(),
        "sealed before the objective"
    );
}

fn temporary_lines(h: &Authority) -> Vec<crate::temporary_items::Event> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::Temporary(a) => Some(a),
            _ => None,
        })
        .collect()
}

/// Orichalcum Survey (rank 2), played: Yahsra gives the orders to a Private
/// First Class, the Azouph Isle seal leads in beside Mulwahah, who hands
/// over the temporary Pickaxe; the points want it (an ordinary pickaxe does
/// not do); the ore's point gives the temporary Orichalcum Ore once, the
/// Qiqirn Miners then stand (they count for nothing), a broken pickaxe is
/// replaced; the ore handed to Mulwahah meets the objective, and the rune
/// pays the points (leader, first time), carries the character out and the
/// temporary items go.
#[test]
fn orichalcum_survey_is_played() {
    let id = 2;
    let m = asl::mission(id).unwrap();
    let helper = m.helper.as_ref().unwrap();
    assert_eq!(
        (helper.name, helper.tool, helper.item),
        ("Mulwahah", 605, 739)
    );
    assert_eq!((m.rank, m.level, m.minutes, m.points), (2, 50, 30, 1200));
    assert_eq!(m.veins.len(), 9);
    let mut w = whitegate(50);
    sentries(&mut w);
    assert!(assault_actions::talk(w.state.as_mut(), RYTAAL));
    assert!(answer(&mut w, 268, 1));
    assert!(assault_actions::talk(w.state.as_mut(), YAHSRA));
    assert!(answer(&mut w, 273, 1 | 2 << 4));
    assert_eq!(lines(&w).last(), Some(&asl::Event::Rank));
    w.state.as_mut().quest_log.give_key(asl::BADGES[0]);
    assert!(assault_actions::talk(w.state.as_mut(), YAHSRA));
    assert!(answer(&mut w, 273, 1 | 2 << 4));
    assert_eq!(w.state.assault.mission(), id);

    let s = asl::staging(m.area).unwrap();
    let mut c = host(s.zone, s.seal_at, 50);
    sentries(&mut c);
    let st = c.state.as_mut();
    st.quest_log = w.state.quest_log;
    st.assault = w.state.assault;
    assert!(assault_actions::talk(c.state.as_mut(), s.giver));
    assert!(assault_actions::talk(c.state.as_mut(), s.seal));
    assert_eq!(arrival(&c), Some(m.start));
    let mut run = c.state.assault_run.unwrap();
    assert!(usize::from(run.vein) < m.veins.len());
    // The test's flat floor bears the points within 3 m of the start's
    // height; the ore lies in one of them (the sixth, 3 m above).
    run.vein = 5;

    // Inside: Mulwahah and the points stand; the miners do not yet.
    let mut h = host(m.zone, m.start.position, 50);
    let st = h.state.as_mut();
    st.assault = c.state.assault;
    st.assault_run = Some(run);
    assault_actions::arrive(h.state.as_mut());
    assert!(h.state.npcs.iter().any(|n| n.id == helper.id));
    for v in &m.veins {
        let near = (-v.at[1] - m.start.position.y).abs() <= 3.;
        assert_eq!(
            h.state
                .npcs
                .iter()
                .any(|n| n.id == v.id && n.name == "Mining Point"),
            near,
            "{:#010x}",
            v.id
        );
    }
    let rune = h.state.npcs.iter().find(|n| n.id == m.rune).unwrap();
    assert!(rune.position.distance(m.rune_at) < 1.);
    for o in &m.mobs {
        assert!(!assault_actions::up(&h.state, o.id));
    }
    // An ordinary pickaxe in the satchel does not work the points.
    assert!(h.state.as_mut().fish_give(605, 1));
    let ore = m.veins[usize::from(run.vein)].id;
    assert!(assault_actions::talk(h.state.as_mut(), ore));
    assert!(h.state.temporary.is_empty());
    assert!(!h.state.assault_run.unwrap().found);
    // Mulwahah hands over the temporary Pickaxe (once).
    assert!(assault_actions::talk(h.state.as_mut(), helper.id));
    assert!(h.state.temporary.has(605));
    assert_eq!(
        temporary_lines(&h).last(),
        Some(&crate::temporary_items::Event::Obtained(605))
    );
    assert!(assault_actions::talk(h.state.as_mut(), helper.id));
    assert_eq!(h.state.temporary.held(), [605]);
    // A broken one is replaced.
    assert!(h.state.as_mut().temporary.take(605));
    assert!(assault_actions::talk(h.state.as_mut(), helper.id));
    assert_eq!(h.state.temporary.held(), [605]);
    // Work the points until the ore comes (a broken pickaxe replaced).
    let other = m.veins[8].id;
    for n in 0..400u64 {
        if h.state.assault_run.unwrap().found {
            break;
        }
        for _ in 0..1 + n % 7 {
            h.state.as_mut().clock.tick();
        }
        if !h.state.temporary.has(605) {
            assert!(assault_actions::talk(h.state.as_mut(), helper.id));
        }
        let at = if n % 3 == 0 { other } else { ore };
        assert!(assault_actions::talk(h.state.as_mut(), at));
    }
    let run = h.state.assault_run.unwrap();
    assert!(run.found && !run.done);
    assert!(h.state.temporary.has(739));
    // The ore's point gives it once.
    for _ in 0..30 {
        for _ in 0..3 {
            h.state.as_mut().clock.tick();
        }
        h.state.as_mut().temporary.give(605);
        assert!(assault_actions::talk(h.state.as_mut(), ore));
    }
    assert_eq!(
        h.state
            .temporary
            .held()
            .iter()
            .filter(|i| **i == 739)
            .count(),
        1
    );
    // The miners stand now, and count for nothing.
    for o in &m.mobs {
        assert!(assault_actions::up(&h.state, o.id), "{:#010x}", o.id);
        assert!(assault_actions::defeated(h.state.as_mut(), o.id));
    }
    assert!(!h.state.assault_run.unwrap().done);
    // The rune is sealed before the hand-over.
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert!(h.state.warp_request.is_none());
    assert!(assault_actions::talk(h.state.as_mut(), helper.id));
    assert!(!h.state.temporary.has(739));
    assert!(h.state.assault_run.unwrap().done);
    assert_eq!(lines(&h).last(), Some(&asl::Event::Unlocked(id)));
    // A pickaxe still held goes with the mission.
    h.state.as_mut().temporary.give(605);
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
    assert_eq!(
        h.state.assault.points(m.area),
        asl::completion_points(m.points, true, true)
    );
    assert!(h.state.assault.complete());
    assert!(h.state.temporary.is_empty());
    assert_eq!(
        temporary_lines(&h).last(),
        Some(&crate::temporary_items::Event::Gone)
    );
}

/// Mission `id` taken at its commander (its rank's badge given), its
/// armband and seal at the staging point, and the character inside at the
/// mission's start (on a flat floor at the start's height) with its escort
/// and allies standing.
fn inside(id: u8) -> Authority {
    inside_over(id, 0.)
}

/// [`inside`] with the flat floor `drop` metres below the start.
fn inside_over(id: u8, drop: f32) -> Authority {
    inside_on(id, |zone, at, level| host(zone, at - Vec3::Y * drop, level))
}

/// [`inside`] on floors that bear every place of the mission (its start,
/// rune, monsters as they join, posts, gates and hatches): flat bands, each
/// under the places within 2 m above its lowest, 12 m past them (as the
/// Limbus sector tests' floors).
fn inside_banded(id: u8) -> Authority {
    let m = asl::mission(id).unwrap();
    let engine = |a: [f32; 3]| Vec3::new(a[0], -a[1], a[2]);
    let mut places: Vec<Vec3> = vec![m.start.position, m.rune_at];
    places.extend(m.mobs.iter().map(|o| engine(asl::joins_at(m, o))));
    places.extend(m.posts.iter().map(|p| engine(p.at)));
    places.extend(m.gates.iter().map(|g| engine(g.at)));
    places.extend(m.hatches.iter().map(|g| engine(g.at)));
    places.extend(m.finds.iter().map(|f| engine(f.at)));
    places.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut triangles = Vec::new();
    let mut rest = places.as_slice();
    while let Some(first) = rest.first() {
        let n = rest.iter().take_while(|p| p.y - first.y <= 2.).count();
        let (band, more) = rest.split_at(n);
        rest = more;
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for p in band {
            lo = lo.min(p.xz());
            hi = hi.max(p.xz());
        }
        let (lo, hi, y) = (lo - 12., hi + 12., first.y);
        triangles.push([[lo.x, y, lo.y], [hi.x, y, hi.y], [hi.x, y, lo.y]]);
        triangles.push([[lo.x, y, lo.y], [lo.x, y, hi.y], [hi.x, y, hi.y]]);
    }
    let floor = CollisionWorld::new(triangles);
    inside_on(id, move |zone, at, level| {
        let g = floor.ground(Vec2::new(at.x, at.z), at.y + 0.5).unwrap();
        host_on(zone, floor, Vec3::new(at.x, g.height, at.z), level)
    })
}

/// [`inside`], the instance area made by `make` (its zone, the start, the
/// level).
fn inside_on(id: u8, make: impl FnOnce(u16, Vec3, u8) -> Authority) -> Authority {
    let m = asl::mission(id).unwrap();
    let area = asl::area_of(id).unwrap();
    let level = m.level.max(50);
    let mut w = whitegate(level);
    sentries(&mut w);
    if m.rank > 1 {
        w.state
            .as_mut()
            .quest_log
            .give_key(asl::BADGES[usize::from(m.rank) - 2]);
    }
    assert!(assault_actions::talk(w.state.as_mut(), RYTAAL));
    assert!(answer(&mut w, 268, 1));
    if m.held {
        // A held mission's orders, as its commander would give them.
        let st = w.state.as_mut();
        st.quest_log.give_key(area.orders);
        st.quest_log.spend_key(asl::ID_TAG);
        st.quest_log.give_key(area.map);
        st.assault.take(id);
    } else {
        assert!(assault_actions::talk(w.state.as_mut(), area.commander));
        assert!(answer(&mut w, area.event, 1 | i32::from(id) << 4));
    }
    assert_eq!(w.state.assault.mission(), id);
    let s = asl::staging(m.area).unwrap();
    let mut c = host(s.zone, s.seal_at, level);
    sentries(&mut c);
    let st = c.state.as_mut();
    st.quest_log = w.state.quest_log;
    st.assault = w.state.assault;
    assert!(assault_actions::talk(c.state.as_mut(), s.giver));
    assert!(assault_actions::talk(c.state.as_mut(), s.seal));
    assert_eq!(arrival(&c), Some(m.start));
    let mut h = make(m.zone, m.start.position, level);
    let st = h.state.as_mut();
    st.assault = c.state.assault;
    st.assault_run = c.state.assault_run;
    st.player.position = m.start.position;
    assault_actions::arrive(h.state.as_mut());
    h
}

/// One authority tick of the mission with the character at `at`.
fn step_at(h: &mut Authority, at: Vec3) {
    let st = h.state.as_mut();
    st.player.position = at;
    st.clock.tick();
    assault_actions::tick(st);
}

/// Seagull Grounded (mission 31): Lageegee gives the orders to a Private
/// Second Class; inside, Excaliace stands at his spot, sets off when the
/// character comes, walks his route (the drawn rooms and fork) while
/// followed 6 m behind, and his arrival unlocks the rune, which pays the
/// points (leader, first time) and carries the character out.
#[test]
fn seagull_grounded_is_played() {
    let id = 31;
    let m = asl::mission(id).unwrap();
    assert_eq!((m.rank, m.level, m.minutes, m.points), (1, 70, 30, 1100));
    assert_eq!(m.square().as_deref(), Some("F-11"));
    let e = m.escort.as_ref().unwrap();
    assert_eq!((e.name, e.id), ("Excaliace", 0x0103_8001));
    assert_eq!(e.legs.len(), 211);
    let mut h = inside(id);
    let walker = h.state.escort.walker.clone().unwrap();
    assert_eq!(walker.id, e.id);
    assert!(h
        .state
        .npcs
        .iter()
        .any(|n| n.id == e.id && n.name == "Excaliace"));
    // Drawn as a person.
    assert_eq!(
        crate::session_actors::presentation_kind(h.state.area.as_deref(), e.id),
        Some(crate::session_actors::SessionKind::Figure)
    );
    // Far from him, he waits.
    for _ in 0..120 {
        step_at(&mut h, walker.position + Vec3::new(40., 0., 0.));
    }
    assert_eq!(
        h.state.escort.walker.as_ref().unwrap().phase,
        crate::escort::Phase::Waiting
    );
    // Followed 6 m behind, he walks to the end of his route.
    let mut said = Vec::new();
    for _ in 0..30 * 60 * 60 {
        let w = h.state.escort.walker.clone().unwrap();
        let behind = Vec3::new(w.heading.sin(), 0., w.heading.cos()) * -6.;
        step_at(&mut h, w.position + behind);
        if let Some(cue) = h.state.resident_talk {
            if said.last() != Some(&cue.serial) {
                said.push(cue.serial);
            }
        }
        if h.state.assault_run.unwrap().done {
            break;
        }
    }
    let w = h.state.escort.walker.clone().unwrap();
    assert_eq!(w.phase, crate::escort::Phase::Arrived);
    let goal = Vec3::new(-485., 0., -75.);
    assert!(Vec2::new(w.position.x - goal.x, w.position.z - goal.z).length() < 1.);
    // He said his start and arrival lines (owned messages).
    assert!(said.len() >= 2);
    assert_eq!(
        h.state.resident_talk.unwrap().show,
        crate::lsb_talk::Show::Text { message: 7545 }
    );
    assert_eq!(lines(&h).last(), Some(&asl::Event::Unlocked(id)));
    // The drawn body stands where he does.
    let npc = h.state.npcs.iter().find(|n| n.id == e.id).unwrap();
    assert_eq!(npc.position, w.position);
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
    assert_eq!(
        h.state.assault.points(m.area),
        asl::completion_points(m.points, true, true)
    );
}

/// Left behind once he walks, Excaliace runs back down his escape and the
/// mission fails: 100 points, and out.
#[test]
fn seagull_grounded_fails_when_excaliace_escapes() {
    let m = asl::mission(31).unwrap();
    let mut h = inside(31);
    let w = h.state.escort.walker.clone().unwrap();
    for _ in 0..20 * 60 {
        let w = h.state.escort.walker.clone().unwrap();
        let behind = Vec3::new(w.heading.sin(), 0., w.heading.cos()) * -6.;
        step_at(&mut h, w.position + behind);
    }
    assert_eq!(
        h.state.escort.walker.as_ref().unwrap().phase,
        crate::escort::Phase::Walking
    );
    let away = w.position + Vec3::new(300., 0., 300.);
    for _ in 0..5 * 60 * 60 {
        step_at(&mut h, away);
        if h.state.assault_run.is_none() {
            break;
        }
    }
    assert!(h.state.assault_run.is_none());
    let l = lines(&h);
    assert!(l.contains(&asl::Event::Escaped(31)), "{l:?}");
    assert!(l.contains(&asl::Event::Failed));
    assert_eq!(arrival(&h), Some(m.exit));
    assert_eq!(h.state.assault.points(m.area), asl::FAILURE_POINTS);
    assert!(h.state.assault.failed());
}

/// Red versus Blue (mission 9): Yahsra gives the orders to a Second
/// Lieutenant; inside, Shailham and his eight stand and follow the
/// character; a soldier's fall leaves the mission on; Raubahn's defeat
/// unlocks the rune, which pays.
#[test]
fn red_versus_blue_is_played() {
    let id = 9;
    let m = asl::mission(id).unwrap();
    assert_eq!((m.rank, m.level, m.minutes, m.points), (9, 70, 30, 1666));
    assert_eq!(m.allies.len(), 9);
    assert_eq!(m.mobs.len(), 18);
    let lead = m.allies.iter().find(|a| a.lead).unwrap();
    assert_eq!(lead.name, "Shailham");
    let mut h = inside(id);
    assert_eq!(h.state.escort.allies.len(), 9);
    for a in &m.allies {
        assert!(h
            .state
            .npcs
            .iter()
            .any(|n| n.id == a.id && n.name == a.name));
    }
    for o in &m.mobs {
        assert!(assault_actions::up(&h.state, o.id), "{:#010x}", o.id);
    }
    // They follow the character 30 m away within some 10 seconds.
    let start = m.start.position;
    let there = start + Vec3::new(30., 0., 0.);
    for _ in 0..12 * 60 {
        step_at(&mut h, there);
    }
    for a in &h.state.escort.allies {
        assert!(
            a.position.distance(there) < crate::escort::FORMATION + 1.,
            "{:#010x}",
            a.id
        );
        let npc = h.state.npcs.iter().find(|n| n.id == a.id).unwrap();
        assert_eq!(npc.position, a.position);
    }
    // A soldier hit to nothing falls and leaves; the mission goes on.
    let soldier = m.allies.iter().find(|a| !a.lead).unwrap();
    escort_actions::hit(h.state.as_mut(), m, soldier.id, u16::MAX);
    assert!(!h.state.npcs.iter().any(|n| n.id == soldier.id));
    assert_eq!(lines(&h).last(), Some(&asl::Event::AllyFell(soldier.id)));
    assert!(!h.state.assault_run.unwrap().failed);
    // Raubahn's defeat meets the objective.
    let raubahn = m.mobs.iter().find(|o| o.role.counts()).unwrap();
    assert_eq!(raubahn.name, "Raubahn");
    assert!(assault_actions::defeated(h.state.as_mut(), raubahn.id));
    assert_eq!(lines(&h).last(), Some(&asl::Event::Unlocked(id)));
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
}

/// Shailham's fall fails Red versus Blue at once: 100 points, and out.
#[test]
fn red_versus_blue_fails_when_shailham_falls() {
    let m = asl::mission(9).unwrap();
    let mut h = inside(9);
    let lead = m.allies.iter().find(|a| a.lead).unwrap();
    escort_actions::hit(h.state.as_mut(), m, lead.id, 10);
    assert!(!h.state.assault_run.unwrap().failed);
    escort_actions::hit(h.state.as_mut(), m, lead.id, u16::MAX);
    assert!(h.state.assault_run.unwrap().failed);
    step_at(&mut h, m.start.position);
    assert!(h.state.assault_run.is_none());
    let l = lines(&h);
    assert!(l.contains(&asl::Event::AllyFell(lead.id)), "{l:?}");
    assert_eq!(arrival(&h), Some(m.exit));
    assert_eq!(h.state.assault.points(m.area), asl::FAILURE_POINTS);
}

/// In Red versus Blue, the Immortals standing beside the red team when the
/// mission begins (Nareema, Udhaaman, Yhalbin) go for the nearest soldiers
/// and hit them, and do not roam meanwhile.
#[test]
fn red_versus_blue_immortals_go_for_the_red_team() {
    let m = asl::mission(9).unwrap();
    let mut h = inside_over(9, 1.5);
    h.summon_quest_spawns().unwrap();
    let near: Vec<u32> = m
        .mobs
        .iter()
        .filter(|o| ["Nareema", "Udhaaman", "Yhalbin"].contains(&o.name))
        .map(|o| o.id)
        .collect();
    assert_eq!(near.len(), 3);
    for id in &near {
        assert!(h.state.area_motion.pose(*id).is_some(), "{id:#010x}");
    }
    let start = m.start.position;
    for _ in 0..20 * 60 {
        step_at(&mut h, start);
    }
    let chasing: Vec<u32> = h.state.escort.chases.iter().map(|c| c.monster).collect();
    for id in &near {
        assert!(chasing.contains(id), "{id:#010x} {chasing:x?}");
    }
    let hurt = h
        .state
        .escort
        .allies
        .iter()
        .filter(|a| a.body.hp < a.body.max_hp)
        .count();
    assert!(hurt > 0);
    let resting: Vec<u32> = escort_actions::chasers(&h.state).collect();
    assert_eq!(resting, chasing);
    // The character fights Nareema: the red team goes to her and strikes.
    let target = near[0];
    let round = crate::practice::Round::for_career(
        crate::practice::Opponent::Area(target),
        h.state.health.hp,
        h.state.career,
    )
    .unwrap();
    let before = round.enemy_hp;
    h.state.as_mut().practice = Some(round);
    for _ in 0..10 * 60 {
        step_at(&mut h, start);
    }
    let at = h.state.area_motion.pose(target).unwrap().position;
    let close = h
        .state
        .escort
        .allies
        .iter()
        .filter(|a| a.position.distance(at) <= crate::escort::REACH + 0.5)
        .count();
    assert!(close > 0);
    assert!(h.state.practice.unwrap().enemy_hp < before);
}

// ---- Fight rules, pets, gates and hatches ----------------------------------

/// One whole authority tick (`Authority::advance`), the character kept
/// whole.
fn advance(h: &mut Authority) {
    let caps = crate::resources::caps(h.state.career);
    h.state.as_mut().health.hp = caps.hp;
    h.advance(1. / 60.).unwrap();
}

fn fighting(h: &Authority, id: u32) -> bool {
    h.state.round_for_actor(id).is_some_and(|r| r.active())
}

/// Set monster `id` on the character, the character 3 m from it.
fn engage(h: &mut Authority, id: u32) {
    let at = h.state.area_actor_position(id);
    h.state
        .as_mut()
        .move_battlefield_player(at + Vec3::new(3., 0., 0.), at);
    assert!(aggro_actions::admit(h.state.as_mut(), id, 0), "{id:#010x}");
    assert!(fighting(h, id), "{id:#010x}");
}

/// Monster `id`'s HP in the character's fight set to `pct` percent.
fn wound(h: &mut Authority, id: u32, pct: u32) {
    let r = h
        .state
        .as_mut()
        .practice
        .as_mut()
        .filter(|r| r.opponent.npc_id() == id)
        .expect("the character's focus");
    r.enemy_hp = (u32::from(r.max_hp()) * pct / 100).max(1) as u16;
}

/// Monster `id`'s HP percent in the character's fight.
fn hp_of(h: &Authority, id: u32) -> u32 {
    let r = h.state.round_for_actor(id).unwrap();
    u32::from(r.enemy_hp) * 100 / u32::from(r.max_hp()).max(1)
}

/// The character's fights stop (the focus stops, the other bodies retire).
fn stop_fights(h: &mut Authority) {
    let state = h.state.as_mut();
    if let Some(r) = state.practice.as_mut() {
        if r.active() {
            r.finish(crate::practice::Outcome::Stopped);
        }
    }
    let ids: Vec<u32> = state
        .area
        .as_ref()
        .map(|a| a.actors().iter().map(|a| a.id).collect())
        .unwrap_or_default();
    for id in ids {
        state.ambient.retire(id);
    }
}

/// The mission's monsters joined the area: each standing one present and
/// seen, each pet and form present and unseen.
fn joined(h: &mut Authority, m: &asl::Mission) {
    h.settle_assault();
    h.settle_pets();
    for o in &m.mobs {
        assert!(h.state.quest_spawn_present(o.id), "{:#010x}", o.id);
        let seen = !matches!(o.role, asl::Role::Pet | asl::Role::Form);
        assert_eq!(h.state.npc_visible(o.id), seen, "{:#010x}", o.id);
    }
}

/// Imperial Agent Rescue (the Training Grounds, rank 1): Isdebaaq gives
/// its orders, Daswil gives the armband, and the seal carries the
/// character to LandSandBoat's instance start. The Warders stand (the
/// beastmasters' lizards join unseen beside them and stand as they
/// fight); the three Dilapidated Gates and Pot Hatches are objects; each
/// standing gate closes its doorway (the character's walk stops at it); a
/// hatch is shut while its gate stands; a Warder's Axe Throw within reach
/// of a gate strikes it (one time in two) and breaks it, which opens its
/// doorway; the drawn hatch behind it holds the agent, which unlocks the
/// rune (J-8), and the rune pays and carries the character out.
#[test]
fn imperial_agent_rescue_is_played() {
    let id = 11;
    let m = asl::mission(id).unwrap();
    assert_eq!(
        (m.rank, m.level, m.minutes, m.points, m.progress),
        (1, 60, 30, 1100, 0)
    );
    assert_eq!(m.square().as_deref(), Some("J-8"));
    let start = asl::tables()
        .entrances
        .iter()
        .find(|e| e.mission == id)
        .unwrap();
    assert_eq!(m.start, start.at);
    // Isdebaaq offers it: the orders for the tag.
    assert!(!m.held);
    let area = asl::area_of(id).unwrap();
    let mut w = whitegate(m.level);
    sentries(&mut w);
    assert!(assault_actions::talk(w.state.as_mut(), RYTAAL));
    assert!(answer(&mut w, 268, 1));
    assert!(assault_actions::talk(w.state.as_mut(), area.commander));
    assert!(answer(&mut w, area.event, 1 | i32::from(id) << 4));
    assert_eq!(lines(&w).last(), Some(&asl::Event::Orders(area.index)));
    assert_eq!(w.state.assault.mission(), id);
    assert!(!w.state.quest_log.has_key(asl::ID_TAG));
    // The Warders' family uses the gate-striking moves.
    let family = crate::monster_skills::table()
        .family_of_variant("Mamool Ja Warder")
        .expect("the Warders' family");
    let moves: Vec<u16> = crate::monster_skills::table()
        .skills(family)
        .iter()
        .filter_map(|s| s.definition().lsb_skill().map(|l| l.id))
        .collect();
    assert!(
        m.strikes.iter().any(|(s, _)| moves.contains(s)),
        "{moves:?}"
    );

    let mut h = inside_banded(id);
    joined(&mut h, m);
    for g in &m.gates {
        assert!(h.state.npcs.iter().any(|n| n.id == g.id), "{:#010x}", g.id);
    }
    for hatch in &m.hatches {
        assert!(h.state.npcs.iter().any(|n| n.id == hatch.id));
    }
    // Each standing gate closes its doorway.
    assert_eq!(
        assault_actions::gate_doorways(&h.state)
            .iter()
            .map(|d| d.id)
            .collect::<Vec<_>>(),
        m.gates.iter().map(|g| g.id).collect::<Vec<_>>()
    );
    let gate_feet = |h: &Authority, id: u32| {
        let g = m.gates.iter().find(|g| g.id == id).unwrap();
        let at = Vec3::new(g.at[0], -g.at[1], g.at[2]);
        let floor = h.state.collision.ground(Vec2::new(at.x, at.z), at.y + 2.);
        Vec3::new(at.x, floor.unwrap().height, at.z)
    };
    let blocked = |h: &Authority, id: u32| {
        let feet = gate_feet(h, id);
        assault_actions::gate_obstacles(&h.state, feet + Vec3::new(0., 0., 5.))
            .iter()
            .any(|b| b.blocks(feet))
    };
    assert!(m.gates.iter().all(|g| blocked(&h, g.id)));
    // A beastmaster Warder calls its lizard as it fights.
    let (bst, lizard) = (0x0104_2002, 0x0104_2003);
    engage(&mut h, bst);
    advance(&mut h);
    assert!(h.state.monster_pets.up(lizard));
    assert!(h.state.npc_visible(lizard));
    stop_fights(&mut h);
    // The drawn hatch, shut behind its gate.
    let run = h.state.assault_run.unwrap();
    let drawn = &m.hatches[usize::from(run.vein)];
    assert!(assault_actions::talk(h.state.as_mut(), drawn.id));
    assert_eq!(
        lines(&h).last(),
        Some(&asl::Event::Hatch(asl::Hatched::Shut))
    );
    assert!(!h.state.assault_run.unwrap().done);
    // A Warder's move far from a gate, or one that is no striking one,
    // strikes none.
    let warder = 0x0104_200c;
    assert!(!assault_actions::strike(h.state.as_mut(), warder, 1736));
    let gate = m.gates.iter().find(|g| g.id == drawn.gate).unwrap();
    let at = Vec3::new(gate.at[0], -gate.at[1], gate.at[2]) + Vec3::new(4., 0., 0.);
    let ground = h
        .state
        .collision
        .ground(Vec2::new(at.x, at.z), at.y + 2.)
        .unwrap()
        .height;
    let at = Vec3::new(at.x, ground, at.z);
    assert!(h.state.as_mut().area_motion.walk_ready(warder, at, 0.));
    assert!(!assault_actions::strike(h.state.as_mut(), warder, 1));
    // Axe Throw: one time in two it strikes the gate, and breaks it.
    let mut tries = 0;
    while !assault_actions::strike(h.state.as_mut(), warder, 1736) {
        h.state.as_mut().clock.tick();
        tries += 1;
        assert!(tries < 64);
    }
    assert!(lines(&h).contains(&asl::Event::GateStruck(gate.id)));
    assert_eq!(lines(&h).last(), Some(&asl::Event::GateBroken(gate.id)));
    assert!(!h.state.assault_run.unwrap().gate_stands(gate.id));
    assert!(!h.state.npcs.iter().any(|n| n.id == gate.id));
    // Its doorway is open; the others stay closed.
    let closed: Vec<u32> = assault_actions::gate_doorways(&h.state)
        .iter()
        .map(|d| d.id)
        .collect();
    assert_eq!(closed.len(), m.gates.len() - 1);
    assert!(!closed.contains(&gate.id));
    assert!(!blocked(&h, gate.id));
    assert!(m
        .gates
        .iter()
        .filter(|g| g.id != gate.id)
        .all(|g| blocked(&h, g.id)));
    // Another hatch stays shut behind its own gate.
    let other = m.hatches.iter().find(|x| x.gate != gate.id).unwrap();
    assert!(assault_actions::talk(h.state.as_mut(), other.id));
    assert_eq!(
        lines(&h).last(),
        Some(&asl::Event::Hatch(asl::Hatched::Shut))
    );
    // The rune is sealed; the drawn hatch holds the agent.
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert!(h.state.warp_request.is_none());
    assert!(assault_actions::talk(h.state.as_mut(), drawn.id));
    assert!(lines(&h).contains(&asl::Event::Hatch(asl::Hatched::Found)));
    assert_eq!(lines(&h).last(), Some(&asl::Event::Unlocked(id)));
    assert!(h.state.assault_run.unwrap().done);
    assert_eq!(
        asl::Event::Unlocked(id).line(),
        "Mission objective completed. Unlocking Rune of Release (J-8)."
    );
    // Opened again, it is empty.
    assert!(assault_actions::talk(h.state.as_mut(), drawn.id));
    assert_eq!(
        lines(&h).last(),
        Some(&asl::Event::Hatch(asl::Hatched::Empty))
    );
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
    assert_eq!(
        h.state.assault.points(m.area),
        asl::completion_points(m.points, true, true)
    );
    assert!(h.state.assault.complete());
}

/// Sagelord Elimination's fight: at 60 and 30 percent of his HP Sagelord
/// Molaal Ja leaves the fight; once nothing fights he stands at another of
/// his places, and his next fight starts at the HP he fled with; at 15
/// percent he warps out, which meets the objective. A beastmaster
/// Trainee calls its lizard.
#[test]
fn sagelord_molaal_ja_flees_and_warps_out() {
    let id = 13;
    let m = asl::mission(id).unwrap();
    let sage = 0x0104_2026;
    let mut h = inside_banded(id);
    joined(&mut h, m);
    let places: Vec<Vec3> = m
        .places(sage)
        .iter()
        .map(|a| Vec3::new(a[0], -a[1], a[2]))
        .collect();
    assert_eq!(places.len(), 4);
    let mut at = h.state.area_actor_position(sage);
    assert!(at.xz().distance(places[0].xz()) < 4.);
    for (wounded, kept) in [(55, 0), (25, 55)] {
        engage(&mut h, sage);
        advance(&mut h);
        if kept > 0 {
            // The fight starts at the HP he fled with.
            assert!(hp_of(&h, sage) <= kept, "{}", hp_of(&h, sage));
        }
        wound(&mut h, sage, wounded);
        advance(&mut h);
        // He leaves the fight; with nothing else fighting, he stands at
        // once at his new place.
        assert!(lines(&h).ends_with(&[asl::Event::Warped(sage)]));
        assert!(!fighting(&h, sage));
        assert!(assault_actions::up(&h.state, sage));
        assert!(h.state.npc_visible(sage));
        let now = h.state.area_actor_position(sage);
        assert!(now.xz().distance(at.xz()) > 10.);
        assert!(
            places.iter().any(|p| p.xz().distance(now.xz()) < 4.),
            "{now}"
        );
        at = now;
    }
    assert!(!h.state.assault_run.unwrap().done);
    engage(&mut h, sage);
    advance(&mut h);
    wound(&mut h, sage, 10);
    advance(&mut h);
    let l = lines(&h);
    assert!(l.ends_with(&[asl::Event::Left(sage), asl::Event::Unlocked(id)]));
    assert!(h.state.assault_run.unwrap().done);
    assert!(!assault_actions::up(&h.state, sage));
    // A beastmaster Trainee's lizard stands as it fights.
    stop_fights(&mut h);
    let (trainee, lizard) = (0x0104_2028, 0x0104_2029);
    engage(&mut h, trainee);
    advance(&mut h);
    assert!(h.state.monster_pets.up(lizard));
}

/// Shooting Down the Baron's fight: the Black Baron starts at one of his
/// five places, drawn per run (the runs' draws reach several), and thirty
/// seconds into each fight he warps to another.
#[test]
fn the_black_baron_starts_anywhere_and_warps() {
    let id = 34;
    let m = asl::mission(id).unwrap();
    let baron = 0x0103_8042;
    let places = m.places(baron);
    assert_eq!(places.len(), 5);
    let mut starts: Vec<[f32; 3]> = (0..32u64)
        .map(|seed| asl::Run::open_seeded(id, seed).place(baron).unwrap())
        .collect();
    starts.sort_by(|a, b| a[0].total_cmp(&b[0]));
    starts.dedup();
    assert!(starts.len() >= 3);
    let mut h = inside_banded(id);
    joined(&mut h, m);
    let at = h.state.area_actor_position(baron);
    let first = h.state.assault_run.unwrap().place(baron).unwrap();
    assert!(at.xz().distance(Vec2::new(first[0], first[2])) < 4.);
    engage(&mut h, baron);
    for _ in 0..29 * 60 {
        advance(&mut h);
        assert!(fighting(&h, baron));
    }
    for _ in 0..62 {
        advance(&mut h);
    }
    assert!(lines(&h).contains(&asl::Event::Warped(baron)));
    assert!(!fighting(&h, baron));
    // Once nothing fights (a Pugil may have joined in), he stands there.
    stop_fights(&mut h);
    advance(&mut h);
    let now = h.state.area_actor_position(baron);
    assert!(now.xz().distance(at.xz()) > 20.);
    assert!(assault_actions::up(&h.state, baron));
}

/// Wamoura Farm Raid's eclosion: a Wamouracampa whose next id is a Ranch
/// Wamoura becomes it 10 to 20 minutes into the mission while out of a
/// fight; the Wamoura stands where it stood and its defeat counts.
#[test]
fn a_wamouracampa_becomes_its_wamoura() {
    let id = 27;
    let m = asl::mission(id).unwrap();
    let pairs = [
        (0x0103_f063, 0x0103_f064),
        (0x0103_f065, 0x0103_f066),
        (0x0103_f06e, 0x0103_f06f),
        (0x0103_f072, 0x0103_f073),
    ];
    let mut h = inside_banded(id);
    joined(&mut h, m);
    let start = h.state.player.position;
    for _ in 0..599 * 60 {
        step_at(&mut h, start);
    }
    for (campa, wamoura) in pairs {
        assert!(assault_actions::up(&h.state, campa));
        assert!(!assault_actions::up(&h.state, wamoura));
    }
    for _ in 0..601 * 60 {
        step_at(&mut h, start);
    }
    for (campa, wamoura) in pairs {
        assert!(lines(&h).contains(&asl::Event::Became(campa, wamoura)));
        assert!(!assault_actions::up(&h.state, campa));
        assert!(assault_actions::up(&h.state, wamoura));
        assert!(h.state.npc_visible(wamoura));
        assert!(
            h.state
                .area_actor_position(wamoura)
                .xz()
                .distance(h.state.area_actor_position(campa).xz())
                < 0.5
        );
    }
    // The Wamoura's defeat counts; its Wamouracampa's going did not.
    assert_eq!(h.state.assault_run.unwrap().progress(), 0);
    assert!(assault_actions::defeated(h.state.as_mut(), pairs[0].1));
    assert_eq!(h.state.assault_run.unwrap().progress(), 1);
    assert!(!assault_actions::defeated(h.state.as_mut(), pairs[0].0));
}

/// Better Than One: Black Shuck calls his six Nocuous Infernos at once at
/// half his HP. The Price is Right: King Goldemar calls a weapon 30
/// seconds into his fight and another a minute later.
#[test]
fn black_shuck_and_king_goldemar_call_their_monsters() {
    let m = asl::mission(30).unwrap();
    let shuck = 0x0103_f0ce;
    let infernos: Vec<u32> = (0x0103_f0cf..=0x0103_f0d4).collect();
    let mut h = inside_banded(30);
    joined(&mut h, m);
    engage(&mut h, shuck);
    advance(&mut h);
    assert!(infernos.iter().all(|i| !h.state.monster_pets.up(*i)));
    wound(&mut h, shuck, 50);
    advance(&mut h);
    for i in &infernos {
        assert!(h.state.monster_pets.up(*i), "{i:#010x}");
        assert!(h.state.npc_visible(*i));
    }

    let m = asl::mission(40).unwrap();
    let king = 0x0103_80d1;
    let weapons: Vec<u32> = (0x0103_80d3..=0x0103_80d7).collect();
    let mut h = inside_banded(40);
    joined(&mut h, m);
    engage(&mut h, king);
    let up = |h: &Authority| {
        weapons
            .iter()
            .filter(|w| h.state.monster_pets.up(**w))
            .count()
    };
    for _ in 0..29 * 60 {
        advance(&mut h);
    }
    assert_eq!(up(&h), 0);
    for _ in 0..62 {
        advance(&mut h);
    }
    assert_eq!(up(&h), 1);
    for _ in 0..60 * 60 {
        advance(&mut h);
    }
    assert_eq!(up(&h), 2);
}

// ---- Imperial Agent Rescue on the owned collision ---------------------------

/// Zone `zone`'s owned collision: its MZB terrain blocks with Y turned up
/// (as `asset_cache::zone::terrain_mesh` flattens them), none without
/// FFXI_DATA_DIR.
fn owned_collision(zone: u16) -> Option<CollisionWorld> {
    let root = std::path::PathBuf::from(owned_tests::reference()?);
    let tables = formats::ftable::FileTables::open(&root).unwrap();
    let file = tables
        .resolve(formats::ftable::zone_slot(u32::from(zone)))
        .unwrap();
    let bytes = std::fs::read(formats::ftable::FileTables::path_for(&root, &file)).unwrap();
    let mut triangles = Vec::new();
    for record in formats::rom::walk_chunks(&bytes).unwrap() {
        let at = record.payload_at();
        let len = record.region().saturating_sub(0x10);
        let Some(payload) = bytes.get(at..at + len) else {
            continue;
        };
        if record.declared & 0x7f != 28 && !formats::mzb::looks_like_mzb(payload) {
            continue;
        }
        for block in formats::mzb::parse_terrain(payload).unwrap().blocks {
            for t in &block.triangles {
                let mut p = t.map(|i| {
                    let [x, y, z] = block
                        .vertices
                        .get(usize::from(i))
                        .copied()
                        .unwrap_or([0.; 3]);
                    [x, -y, z]
                });
                if block.mirrored {
                    p.swap(1, 2);
                }
                triangles.push(p);
            }
        }
    }
    Some(CollisionWorld::new(triangles))
}

fn send_input(h: &mut Authority, movement: Vec2, yaw: f32) {
    let bytes = Request {
        sequence: h.next_sequence(),
        command: Command::Input { movement, yaw },
    }
    .encode()
    .unwrap();
    h.receive(&bytes).unwrap();
}

/// The character walks (the authority's movement, run input) along the
/// floor walked from its feet (`Reach`, meeting `bodies`) to the cell
/// nearest `to` within `within` across: the way back through the cells,
/// each one's nearest neighbour on its walked distance. `false` when the
/// walk reaches no such cell or the character does not arrive.
fn walk_to(h: &mut Authority, bodies: &[BodyObstacle], to: Vec3, within: f32) -> bool {
    (0..4).any(|_| walk_once(h, bodies, to, within))
}

/// One try of []: the way planned from where the character stands.
fn walk_once(h: &mut Authority, bodies: &[BodyObstacle], to: Vec3, within: f32) -> bool {
    use crate::navigation::Reach;
    let from = h.state.player.position;
    let r = Reach::around(&h.state.collision, from, bodies, &[to], 1500., 400_000);
    let cells: Vec<(Vec3, f32)> = r.cells().collect();
    let Some(goal) = cells
        .iter()
        .filter(|(c, _)| c.xz().distance(to.xz()) <= within && (c.y - to.y).abs() <= 3.)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .copied()
    else {
        return false;
    };
    // A step whose line has standing floor all along it (the walk's grid
    // takes some steps over a gap or round a corner a walker on the
    // original rules falls into or catches on).
    let world = &h.state.collision;
    let floored = |a: Vec3, b: Vec3, clear: bool| {
        (0..=20).all(|i| {
            let p = a.lerp(b, i as f32 / 20.);
            world.ground(p.xz(), a.y.max(b.y) + 0.6).is_some_and(|g| {
                g.height >= a.y.min(b.y) - 0.6
                    && (!clear || world.can_stand(p.with_y(g.height), 0.35))
            })
        })
    };
    let mut path = vec![goal.0];
    let mut here = goal;
    while here.1 > 0. {
        // A clear step first, else one with floor all along it.
        let Some(back) = cells
            .iter()
            .filter(|(c, d)| {
                *d < here.1 - 0.01
                    && c.xz().distance(here.0.xz()) < 2.9
                    && (c.y - here.0.y).abs() < 1.6
                    && floored(*c, here.0, false)
            })
            .min_by(|a, b| {
                (!floored(a.0, here.0, true))
                    .cmp(&!floored(b.0, here.0, true))
                    .then((a.1 + a.0.distance(here.0)).total_cmp(&(b.1 + b.0.distance(here.0))))
            })
            .copied()
        else {
            return false;
        };
        path.push(back.0);
        here = back;
    }
    path.reverse();
    for w in path {
        let mut arrived = false;
        for _ in 0..240 {
            let d = w.xz() - h.state.player.position.xz();
            if d.length() < 0.15 {
                arrived = true;
                break;
            }
            send_input(h, Vec2::Y, (-d.x).atan2(-d.y));
            advance(h);
        }
        if !arrived {
            send_input(h, Vec2::ZERO, 0.);
            return false;
        }
    }
    send_input(h, Vec2::ZERO, 0.);
    advance(h);
    true
}

/// The character runs (the authority's movement, run input, walking the
/// last 25 cm to each cell) the way the player's reach plans from its feet
/// (`Reach::by_player`: 1 m cells, drops off ledges taken) to the cell
/// nearest `to`, and ends within
/// `within` across of `to`. `false` when no way is found or the character
/// does not arrive (planned again from where it stands, up to four times).
fn run_way(h: &mut Authority, to: Vec3, within: f32) -> bool {
    use crate::navigation::Reach;
    for _ in 0..4 {
        let from = h.state.player.position;
        // Round the bodies standing in the area (its monsters).
        let bodies = h
            .state
            .area
            .as_ref()
            .map_or_else(Vec::new, |a| h.state.area_motion.bodies(a));
        let r = Reach::by_player(
            &h.state.collision,
            from,
            &bodies,
            &[to],
            1.,
            (3000., 600_000),
        );
        let Some(way) = r.way_to(to) else {
            return false;
        };
        let mut arrived = true;
        for w in way.into_iter().skip(1) {
            arrived = false;
            for _ in 0..240 {
                let d = w.xz() - h.state.player.position.xz();
                // Within a walking tick of the cell: arrived (the plan's
                // steps start on the cell; a corner the run would cut
                // can stop the character).
                use crate::collision::{RUN_SPEED, WALK_FACTOR, WALK_INPUT};
                if d.length() <= RUN_SPEED * WALK_FACTOR / 60. {
                    arrived = true;
                    break;
                }
                // Running, then walking the last stretch.
                let input = if d.length() > 0.25 { 1. } else { WALK_INPUT };
                send_input(h, Vec2::Y * input, (-d.x).atan2(-d.y));
                advance(h);
            }
            if !arrived {
                break;
            }
        }
        send_input(h, Vec2::ZERO, 0.);
        advance(h);
        let at = h.state.player.position;
        if arrived && at.xz().distance(to.xz()) <= within && (at.y - to.y).abs() <= 3. {
            return true;
        }
    }
    false
}

/// The gate mission's closed doorways as bodies.
fn doorway_bodies(h: &Authority) -> Vec<BodyObstacle> {
    assault_actions::gate_doorways(&h.state)
        .iter()
        .flat_map(crate::field_doors::Door::obstacles)
        .collect()
}

/// Imperial Agent Rescue played on the Training Grounds' owned collision
/// (riser landing rule 2), the character moved by the authority's own
/// movement: from LandSandBoat's start it walks to the gate before the
/// drawn hatch; walking on toward the hatch, the standing gate's doorway
/// stops it; a Warder's Axe Throw breaks the gate, and the character walks
/// through the open doorway to the hatch, finds the agent, walks back to
/// the rune and is carried out. Returns early without FFXI_DATA_DIR.
#[test]
fn imperial_agent_rescue_is_played_on_the_owned_collision() {
    let id = 11;
    let m = asl::mission(id).unwrap();
    let Some(world) = owned_collision(m.zone) else {
        return;
    };
    let mut h = inside_on(id, move |zone, at, level| {
        let g = world.ground(Vec2::new(at.x, at.z), at.y + 2.5).unwrap();
        host_on(zone, world, Vec3::new(at.x, g.height, at.z), level)
    });
    assert!(h.state.collision.sloped_landings());
    let g = h
        .state
        .collision
        .ground(
            Vec2::new(m.start.position.x, m.start.position.z),
            m.start.position.y + 2.5,
        )
        .unwrap();
    h.state.as_mut().player =
        crate::collision::Player::new(Vec3::new(m.start.position.x, g.height, m.start.position.z));
    joined(&mut h, m);
    let engine = |a: [f32; 3]| Vec3::new(a[0], -a[1], a[2]);
    let run = h.state.assault_run.unwrap();
    let drawn = &m.hatches[usize::from(run.vein)];
    let gate = m.gates.iter().find(|g| g.id == drawn.gate).unwrap();
    let gate_at = h
        .state
        .npcs
        .iter()
        .find(|n| n.id == gate.id)
        .unwrap()
        .position;
    let hatch_at = engine(drawn.at);
    // To the gate (within 7 m: a Warder drawn there can strike it).
    let bodies = doorway_bodies(&h);
    assert!(walk_to(&mut h, &bodies, gate_at, asl::GATE_REACH - 3.));
    let before = h.state.player.position;
    assert!(before.xz().distance(gate_at.xz()) <= asl::GATE_REACH - 3. + 0.5);
    // On toward the hatch: the doorway stops the character.
    let d = hatch_at.xz() - before.xz();
    send_input(&mut h, Vec2::Y, (-d.x).atan2(-d.y));
    for _ in 0..8 * 60 {
        advance(&mut h);
    }
    send_input(&mut h, Vec2::ZERO, 0.);
    advance(&mut h);
    let held = h.state.player.position;
    assert!(
        held.xz().distance(hatch_at.xz()) > 12.,
        "{held} past the gate at {gate_at}"
    );
    // A Warder beside the character throws its axe at the gate.
    stop_fights(&mut h);
    let warder = 0x0104_200c;
    // (On the floor 2 to 4 m from the character, out of its way.)
    let back = [2f32, 3., 4.]
        .into_iter()
        .flat_map(|r| {
            (0..16).map(move |k| {
                let a = std::f32::consts::TAU * k as f32 / 16.;
                held + Vec3::new(a.cos(), 0., a.sin()) * r
            })
        })
        .find_map(|p| {
            let g = h.state.collision.ground(p.xz(), held.y + 1.)?;
            let p = p.with_y(g.height);
            ((g.height - held.y).abs() < 1.
                && h.state.collision.can_stand(p, 0.4)
                && p.xz().distance(gate_at.xz()) <= asl::GATE_REACH)
                .then_some(p)
        })
        .unwrap();
    assert!(h.state.as_mut().area_motion.walk_ready(warder, back, 0.));
    let mut tries = 0;
    while !assault_actions::strike(h.state.as_mut(), warder, 1736) {
        h.state.as_mut().clock.tick();
        tries += 1;
        assert!(tries < 64);
    }
    assert_eq!(lines(&h).last(), Some(&asl::Event::GateBroken(gate.id)));
    // Through the open doorway to the hatch, which holds the agent.
    let bodies = doorway_bodies(&h);
    assert_eq!(
        assault_actions::gate_doorways(&h.state).len(),
        m.gates.len() - 1
    );
    assert!(walk_to(&mut h, &bodies, hatch_at, 3.5), "to the hatch");
    assert!(assault_actions::talk(h.state.as_mut(), drawn.id));
    assert!(lines(&h).contains(&asl::Event::Hatch(asl::Hatched::Found)));
    assert!(h.state.assault_run.unwrap().done);
    // Back to the rune, which carries the character out.
    assert!(walk_to(&mut h, &bodies, m.rune_at, 3.), "to the rune");
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
    assert!(h.state.assault.complete());
}

// ---- The instance areas walked on the owned collision ------------------------

/// Mission `id` on its area's owned collision (under the scene's rule), the
/// character at the start: it walks with the authority's own movement
/// (`run_way`) to the place where the monster `target` stands as the run
/// opens (the fights stopped first; the monsters stand as bodies the way
/// goes round), then to the Rune of Release. Returns early without
/// FFXI_DATA_DIR.
fn walked_on_the_owned_collision(id: u8, target: u32) {
    let m = asl::mission(id).unwrap();
    let Some(world) = owned_collision(m.zone) else {
        return;
    };
    let mut h = inside_on(id, move |zone, at, level| {
        let g = world.ground(Vec2::new(at.x, at.z), at.y + 2.5).unwrap();
        host_on(zone, world, Vec3::new(at.x, g.height, at.z), level)
    });
    let g = h
        .state
        .collision
        .ground(
            Vec2::new(m.start.position.x, m.start.position.z),
            m.start.position.y + 2.5,
        )
        .unwrap();
    h.state.as_mut().player =
        crate::collision::Player::new(Vec3::new(m.start.position.x, g.height, m.start.position.z));
    joined(&mut h, m);
    let at = h
        .state
        .npcs
        .iter()
        .find(|n| n.id == target)
        .unwrap()
        .position;
    stop_fights(&mut h);
    let start = h.state.player.position;
    assert!(run_way(&mut h, at, 3.5), "from {start} to {at}");
    assert!(
        run_way(&mut h, m.rune_at, 3.5),
        "to the rune at {}",
        m.rune_at
    );
}

/// Leujaoam Sanctum (riser landing rule 2): from Leujaoam Cleansing's start
/// over the terraces' risers to a Leujaoam Worm, and on to the rune.
#[test]
fn leujaoam_sanctum_is_walked_on_the_owned_collision() {
    walked_on_the_owned_collision(1, 0x0104_5002);
}

/// Periqia (riser landing rule 2): from Seagull Grounded's start through
/// the doorways' sloped-floor sills to an Arrapago Crab and on to the rune.
#[test]
fn periqia_is_walked_on_the_owned_collision() {
    walked_on_the_owned_collision(31, 0x0103_8002);
}

/// Ilrusi Atoll: from Extermination's start to a Carrion Leech that the
/// straight 2 m walk did not reach, and on to the rune.
#[test]
fn ilrusi_atoll_is_walked_on_the_owned_collision() {
    walked_on_the_owned_collision(43, 0x0103_7027);
}

/// Find mission `id` played inside: its finds stand with their pages, its
/// monsters stand as guards whose defeats count for nothing, the rune stays
/// sealed until the last find, a find examined again counts once, and the
/// rune then pays the points (leader, first time) and carries the
/// character out.
fn play_finds(id: u8, kind: asl::FindKind, first: &str, found: &str) {
    let m = asl::mission(id).unwrap();
    assert_eq!(usize::from(m.progress), m.finds.len());
    assert!(m.finds.iter().all(|f| f.kind == kind));
    let mut h = inside_banded(id);
    for f in &m.finds {
        let npc = h.state.npcs.iter().find(|n| n.id == f.id).unwrap();
        assert_eq!((npc.name.as_str(), npc.pages[0].as_str()), (f.name, first));
    }
    for o in &m.mobs {
        assert!(assault_actions::up(&h.state, o.id), "{:#010x}", o.id);
        assert_eq!(o.role, asl::Role::Guard);
        assert!(assault_actions::defeated(h.state.as_mut(), o.id));
    }
    assert!(!h.state.assault_run.unwrap().done);
    let (last, rest) = m.finds.split_last().unwrap();
    for f in rest {
        assert!(assault_actions::talk(h.state.as_mut(), f.id));
        assert_eq!(lines(&h).last(), Some(&asl::Event::Found(f.id)));
        // Examined again: found already, nothing more.
        assert!(assault_actions::talk(h.state.as_mut(), f.id));
        assert_eq!(lines(&h).last(), Some(&asl::Event::Found(f.id)));
        let npc = h.state.npcs.iter().find(|n| n.id == f.id).unwrap();
        assert_eq!(npc.pages[0], found);
        assert!(!h.state.assault_run.unwrap().done);
    }
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert!(h.state.warp_request.is_none());
    assert!(assault_actions::talk(h.state.as_mut(), last.id));
    assert!(h.state.assault_run.unwrap().done);
    let seen = lines(&h);
    assert_eq!(
        &seen[seen.len() - 2..],
        &[asl::Event::Found(last.id), asl::Event::Unlocked(id)]
    );
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
    assert_eq!(
        h.state.assault.points(m.area),
        asl::completion_points(m.points, true, true)
    );
    assert!(h.state.assault.complete());
}

/// Find mission `id` failed by its time limit with one find short: 100
/// points and out, and a find examined after that counts for nothing.
fn finds_fail_in_time(id: u8) {
    let m = asl::mission(id).unwrap();
    let mut h = inside_banded(id);
    let (last, rest) = m.finds.split_last().unwrap();
    for f in rest {
        assert!(assault_actions::talk(h.state.as_mut(), f.id));
    }
    for _ in 0..m.limit() {
        assault_actions::tick(h.state.as_mut());
    }
    assert_eq!(arrival(&h), Some(m.exit));
    assert!(h.state.assault.failed() && !h.state.assault.complete());
    assert_eq!(h.state.assault.points(m.area), asl::FAILURE_POINTS);
    assert!(h.state.assault_run.is_none());
    assert!(lines(&h).contains(&asl::Event::Failed));
    let mut run = asl::Run::open(id);
    for f in rest {
        assert_eq!(run.find(f.id), Some(false));
    }
    assert!(run.fail());
    assert_eq!(run.find(last.id), None);
    assert!(!run.done);
}

/// Saving Private Ryaaf (Periqia, rank 3, 30 minutes, 1,210 points):
/// Ryaaf, Balarahb and Rhagmakah rescued; the Cursed Chigoes and
/// Experimental Undead stand as guards.
#[test]
fn saving_private_ryaaf_is_played() {
    let m = asl::mission(33).unwrap();
    assert_eq!((m.rank, m.level, m.minutes, m.points), (3, 70, 30, 1210));
    let names: Vec<_> = m.finds.iter().map(|f| f.name).collect();
    assert_eq!(names, ["Ryaaf", "Balarahb", "Rhagmakah"]);
    play_finds(
        33,
        asl::FindKind::Captive,
        asl::text::CAPTIVE,
        asl::text::CAPTIVE_FREE,
    );
}

#[test]
fn saving_private_ryaaf_fails_in_time() {
    finds_fail_in_time(33);
}

/// Building Bridges (Periqia, rank 5, 15 minutes, 1,200 points): the four
/// Bridge Switches thrown.
#[test]
fn building_bridges_is_played() {
    let m = asl::mission(35).unwrap();
    assert_eq!((m.rank, m.level, m.minutes, m.points), (5, 70, 15, 1200));
    assert_eq!(m.finds.len(), 4);
    assert!(m.mobs.is_empty());
    play_finds(
        35,
        asl::FindKind::Switch,
        asl::text::SWITCH,
        asl::text::SWITCH_DONE,
    );
}

#[test]
fn building_bridges_fails_in_time() {
    finds_fail_in_time(35);
}

/// Egg Conservation (Lebros Cavern, rank 8): the six Qiqirn Egglers,
/// placed by the table's rule, all targets.
#[test]
fn egg_conservation_is_played() {
    let m = asl::mission(28).unwrap();
    assert!(!m.held);
    assert_eq!(
        (m.rank, m.level, m.minutes, m.points, m.progress),
        (8, 70, 30, 1333, 6)
    );
    assert!(m.mobs.iter().all(|o| o.role == asl::Role::Target));
    play_mission(28);
}

/// Operation: Black Pearl (Lebros Cavern, rank 9): Jorporbor the
/// Hellraker, placed by the table's rule with his first wave as guards;
/// his fall meets the objective.
#[test]
fn operation_black_pearl_is_played() {
    let m = asl::mission(29).unwrap();
    assert!(!m.held);
    assert_eq!(
        (m.rank, m.level, m.minutes, m.points, m.progress),
        (9, 70, 30, 1200, 1)
    );
    assert_eq!(m.mobs[0].name, "Jorporbor the Hellraker");
    assert_eq!(m.mobs[0].role, asl::Role::Boss);
    assert!(m.mobs[1..].iter().all(|o| o.role == asl::Role::Guard));
    play_mission(29);
}

/// Operation: Black Pearl failed by its time limit, Jorporbor standing.
#[test]
fn operation_black_pearl_fails_in_time() {
    let m = asl::mission(29).unwrap();
    let mut h = inside(29);
    for o in &m.mobs[1..] {
        assert!(assault_actions::defeated(h.state.as_mut(), o.id));
    }
    assert!(!h.state.assault_run.unwrap().done);
    for _ in 0..m.limit() {
        assault_actions::tick(h.state.as_mut());
    }
    assert_eq!(arrival(&h), Some(m.exit));
    assert!(h.state.assault.failed() && !h.state.assault.complete());
    assert_eq!(h.state.assault.points(m.area), asl::FAILURE_POINTS);
}

/// Blitzkrieg (the Training Grounds, rank 7): the 25 Molted monsters and
/// the Festive Firedrake, placed by the table's rule, all targets.
#[test]
fn blitzkrieg_is_played() {
    let m = asl::mission(17).unwrap();
    assert!(!m.held);
    assert_eq!(
        (m.rank, m.level, m.minutes, m.points, m.progress),
        (7, 70, 30, 1000, 26)
    );
    assert!(m.mobs.iter().all(|o| o.role.counts()));
    assert_eq!(m.mobs.last().unwrap().role, asl::Role::Boss);
    play_mission(17);
}

/// Deserter (Ilrusi Atoll, rank 8): the eleven Lamiae and Merrows at
/// LandSandBoat's rows, all targets; the ten Draugars are guards.
#[test]
fn deserter_is_played() {
    let m = asl::mission(48).unwrap();
    assert!(!m.held);
    assert_eq!(
        (m.rank, m.level, m.minutes, m.points, m.progress),
        (8, 70, 30, 1333, 11)
    );
    assert!(m
        .mobs
        .iter()
        .all(|o| (o.role == asl::Role::Guard) == (o.name == "Draugar")));
    assert_eq!(m.rune_at, m.start.position);
    play_mission(48);
}

/// Deserter failed by its time limit with one deserter left.
#[test]
fn deserter_fails_in_time() {
    let m = asl::mission(48).unwrap();
    let mut h = inside(48);
    let targets: Vec<u32> = m
        .mobs
        .iter()
        .filter(|o| o.role.counts())
        .map(|o| o.id)
        .collect();
    for id in &targets[1..] {
        assert!(assault_actions::defeated(h.state.as_mut(), *id));
    }
    assert!(!h.state.assault_run.unwrap().done);
    for _ in 0..m.limit() {
        assault_actions::tick(h.state.as_mut());
    }
    assert_eq!(arrival(&h), Some(m.exit));
    assert!(h.state.assault.failed() && !h.state.assault.complete());
    assert_eq!(h.state.assault.points(m.area), asl::FAILURE_POINTS);
    assert!(lines(&h).contains(&asl::Event::Failed));
}

/// Demolition Duty (Ilrusi Atoll, rank 4): five wrecks, placed by the
/// table's rule, each brought down once; the eight Imps are guards.
#[test]
fn demolition_duty_is_played() {
    let m = asl::mission(44).unwrap();
    assert!(!m.held);
    assert_eq!(
        (m.rank, m.level, m.minutes, m.points, m.progress),
        (4, 50, 30, 1000, 5)
    );
    assert!(m.mobs.iter().all(|o| o.name == "Imp"));
    play_finds(
        44,
        asl::FindKind::Wreck,
        asl::text::WRECK,
        asl::text::WRECK_DONE,
    );
}

/// Demolition Duty failed by its time limit with one wreck standing.
#[test]
fn demolition_duty_fails_in_time() {
    finds_fail_in_time(44);
}

/// The find missions of the last ten, each played through: its finds
/// stand with their pages, its monsters as guards, and the rune pays.
#[test]
fn counting_sheep_is_played() {
    play_some_finds(
        5,
        asl::FindKind::Sheep,
        asl::text::SHEEP,
        asl::text::SHEEP_DONE,
    );
}

#[test]
fn breaking_morale_is_played() {
    play_some_finds(
        14,
        asl::FindKind::Crate,
        asl::text::CRATE,
        asl::text::CRATE_DONE,
    );
}

#[test]
fn imperial_treasure_retrieval_is_played() {
    play_some_finds(
        16,
        asl::FindKind::Coffer,
        asl::text::COFFER,
        asl::text::COFFER_DONE,
    );
}

#[test]
fn lebros_supplies_is_played() {
    play_finds(
        22,
        asl::FindKind::Soldier,
        asl::text::SOLDIER,
        asl::text::SOLDIER_DONE,
    );
}

#[test]
fn apkallu_breeding_is_played() {
    play_some_finds(
        26,
        asl::FindKind::Apkallu,
        asl::text::APKALLU,
        asl::text::APKALLU_DONE,
    );
}

#[test]
fn apkallu_seizure_is_played() {
    play_some_finds(
        46,
        asl::FindKind::Herd,
        asl::text::HERD,
        asl::text::HERD_DONE,
    );
}

#[test]
fn lebros_supplies_fails_in_time() {
    finds_fail_in_time(22);
}

/// A find mission that asks fewer finds than it holds (`progress` of
/// them): the finds stand with their pages, the guards stand, the rune
/// stays sealed until the progress-th find, and then pays.
fn play_some_finds(id: u8, kind: asl::FindKind, first: &str, found: &str) {
    let m = asl::mission(id).unwrap();
    assert!(!m.held);
    assert!(m.finds.iter().all(|f| f.kind == kind));
    assert!(m.mobs.iter().all(|o| o.role == asl::Role::Guard));
    let mut h = inside_banded(id);
    for f in &m.finds {
        let npc = h.state.npcs.iter().find(|n| n.id == f.id).unwrap();
        assert_eq!((npc.name.as_str(), npc.pages[0].as_str()), (f.name, first));
    }
    let need = usize::from(m.progress);
    for (i, f) in m.finds.iter().take(need).enumerate() {
        if i + 1 < need {
            assert!(assault_actions::talk(h.state.as_mut(), m.rune));
            assert!(h.state.warp_request.is_none());
        }
        assert!(assault_actions::talk(h.state.as_mut(), f.id));
        assert_eq!(
            h.state.assault_run.unwrap().done,
            i + 1 == need,
            "find {i} of {need}"
        );
    }
    // Examined again: found already, nothing more.
    assert!(assault_actions::talk(h.state.as_mut(), m.finds[0].id));
    let npc = h.state.npcs.iter().find(|n| n.id == m.finds[0].id).unwrap();
    assert_eq!(npc.pages[0], found);
    assert!(lines(&h).contains(&asl::Event::Unlocked(id)));
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
    assert!(h.state.assault.complete());
}

/// Lost and Found (Ilrusi Atoll, rank 7): 15 spots, one holding the ring,
/// drawn per run; another searched says how far the ring is and costs
/// nothing; the ring found meets the objective and the full points are
/// paid.
#[test]
fn lost_and_found_is_played() {
    let id = 47;
    let m = asl::mission(id).unwrap();
    assert_eq!(m.finds.len(), 15);
    assert!(m.finds.iter().all(|f| f.kind == asl::FindKind::Clue));
    let mut h = inside_banded(id);
    let ring = h.state.assault_run.unwrap().culprit().unwrap();
    let other = m.finds.iter().find(|f| f.id != ring).unwrap();
    assert!(assault_actions::talk(h.state.as_mut(), other.id));
    let Some(asl::Event::Accused(who, Some(_))) = lines(&h).last().copied() else {
        panic!("{:?}", lines(&h).last());
    };
    assert_eq!(who, other.id);
    assert!(lines(&h).last().unwrap().line().contains("Tian Tian"));
    assert!(!h.state.assault_run.unwrap().done);
    assert!(assault_actions::talk(h.state.as_mut(), ring));
    assert!(h.state.assault_run.unwrap().done);
    assert_eq!(h.state.assault_run.unwrap().base_points(), m.points);
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
}

/// Desperately Seeking Cephalopods (Ilrusi Atoll, rank 9): the Orobon,
/// placed by the table's rule among the Qiqirn Pecheurs (guards), is the
/// boss whose fall meets the objective.
#[test]
fn desperately_seeking_cephalopods_is_played() {
    let m = asl::mission(49).unwrap();
    assert_eq!(m.mobs[0].name, "Orobon");
    assert_eq!(m.mobs[0].role, asl::Role::Boss);
    play_mission(49);
}

/// Escort Professor Chanoix (Leujaoam Sanctum, rank 3): the professor
/// stands beside the start as the lead ally; walking him to the goal meets
/// the objective, and the rune pays.
#[test]
fn escort_professor_chanoix_is_played() {
    let m = asl::mission(3).unwrap();
    assert_eq!(m.progress, 0);
    assert!(m.mobs.iter().all(|o| o.role == asl::Role::Guard));
    let goal = m.goal.unwrap();
    let goal = Vec3::new(goal[0], -goal[1], goal[2]);
    let mut h = inside_banded(3);
    let lead = m.allies.iter().find(|a| a.lead).unwrap();
    assert_eq!(lead.name, "Clavauert B Chanoix");
    assert!(h.state.npcs.iter().any(|n| n.id == lead.id));
    for _ in 0..60 {
        step_at(&mut h, m.start.position);
    }
    assert!(!h.state.assault_run.unwrap().done);
    // The professor brought within reach of the goal.
    let f = h
        .state
        .escort
        .allies
        .iter_mut()
        .find(|a| a.id == lead.id)
        .unwrap();
    f.position = goal;
    step_at(&mut h, goal);
    assert!(h.state.assault_run.unwrap().done);
    assert!(lines(&h).contains(&asl::Event::Unlocked(3)));
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
    assert!(h.state.assault.complete());
}

/// The professor's fall fails Escort Professor Chanoix.
#[test]
fn escort_professor_chanoix_fails_when_the_professor_falls() {
    let m = asl::mission(3).unwrap();
    let mut h = inside_banded(3);
    let lead = m.allies.iter().find(|a| a.lead).unwrap();
    escort_actions::hit(h.state.as_mut(), m, lead.id, u16::MAX);
    assert!(h.state.assault_run.unwrap().failed);
    assert!(lines(&h).contains(&asl::Event::AllyFell(lead.id)));
}

/// Azure Ailments (Mamool Ja Training Grounds, rank 9): Garjham records
/// the character's negative statuses; with none new he says so, and the
/// third distinct one meets the objective.
#[test]
fn azure_ailments_is_played() {
    use crate::monster_skills::{Effect as E, Status as S};
    let m = asl::mission(19).unwrap();
    assert_eq!(m.progress, 3);
    assert_eq!(m.finds.len(), 1);
    assert_eq!(m.finds[0].kind, asl::FindKind::Physician);
    let garjham = m.finds[0].id;
    let mut h = inside_banded(19);
    let npc = h.state.npcs.iter().find(|n| n.id == garjham).unwrap();
    assert_eq!(npc.pages[0], asl::text::PHYSICIAN);
    // Nothing on the character: nothing recorded.
    assert!(assault_actions::talk(h.state.as_mut(), garjham));
    assert_eq!(
        lines(&h).last(),
        Some(&asl::Event::NothingToRecord(garjham))
    );
    // STR Down and Disease: two recorded.
    let now = h.state.clock.ticks();
    h.state
        .monster_statuses
        .afflict(0, E::Status(S::StrDown), now, 600, 10);
    h.state
        .monster_statuses
        .afflict(0, E::Status(S::Disease), now, 600, 0);
    assert!(assault_actions::talk(h.state.as_mut(), garjham));
    assert_eq!(lines(&h).last(), Some(&asl::Event::Recorded(garjham, 2, 3)));
    assert!(!h.state.assault_run.unwrap().done);
    // The same again: nothing new.
    assert!(assault_actions::talk(h.state.as_mut(), garjham));
    assert_eq!(
        lines(&h).last(),
        Some(&asl::Event::NothingToRecord(garjham))
    );
    // Attack Down: the third meets the objective.
    h.state
        .monster_statuses
        .afflict(0, E::Status(S::AttackDown), now, 600, 10);
    assert!(assault_actions::talk(h.state.as_mut(), garjham));
    assert_eq!(lines(&h).last(), Some(&asl::Event::Unlocked(19)));
    assert!(lines(&h).contains(&asl::Event::Recorded(garjham, 3, 3)));
    assert!(h.state.assault_run.unwrap().done);
    assert!(assault_actions::talk(h.state.as_mut(), garjham));
    let npc = h.state.npcs.iter().find(|n| n.id == garjham).unwrap();
    assert_eq!(npc.pages[0], asl::text::PHYSICIAN_DONE);
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
    assert!(h.state.assault.complete());
}

/// Searat Salvation (Ilrusi Atoll, rank 5): five Qiqirn Divers, placed by
/// the table's rule, each sent back to its chief once.
#[test]
fn searat_salvation_is_played() {
    let m = asl::mission(45).unwrap();
    assert!(!m.held);
    assert_eq!(
        (m.rank, m.level, m.minutes, m.points, m.progress),
        (5, 60, 15, 1166, 5)
    );
    assert!(m.mobs.is_empty());
    play_finds(
        45,
        asl::FindKind::Diver,
        asl::text::DIVER,
        asl::text::DIVER_DONE,
    );
}

/// Searat Salvation failed by its time limit with one diver left.
#[test]
fn searat_salvation_fails_in_time() {
    finds_fail_in_time(45);
}

/// Evade and Escape (Lebros Cavern, rank 4): three switches, placed by the
/// table's rule, each pressed once; the three Dahaks are guards.
#[test]
fn evade_and_escape_is_played() {
    let m = asl::mission(24).unwrap();
    assert!(!m.held);
    assert_eq!(
        (m.rank, m.level, m.minutes, m.points, m.progress),
        (4, 70, 30, 1000, 3)
    );
    assert_eq!((m.finds.len(), m.mobs.len()), (3, 3));
    assert!(m.mobs.iter().all(|o| o.name == "Dahak"));
    play_finds(
        24,
        asl::FindKind::Lever,
        asl::text::LEVER,
        asl::text::LEVER_DONE,
    );
}

/// Evade and Escape failed by its time limit with one switch left.
#[test]
fn evade_and_escape_fails_in_time() {
    finds_fail_in_time(24);
}

/// Supplies Recovery (Leujaoam Sanctum, rank 6, 30 minutes, 1,000
/// points): the Immortals Gasharyad and Salimuhl stand beside the
/// character as allies and the ten Imps stand; an Imp the Immortals' blow
/// fells is their supply, one the character fells its own; the character's
/// sixth wins the race and unlocks the rune, which pays.
#[test]
fn supplies_recovery_is_played() {
    let id = 6;
    let m = asl::mission(id).unwrap();
    assert_eq!((m.rank, m.level, m.minutes, m.points), (6, 70, 30, 1000));
    assert_eq!(m.race, Some(6));
    let names: Vec<_> = m.allies.iter().map(|a| a.name).collect();
    assert_eq!(names, ["Gasharyad", "Salimuhl"]);
    let imps: Vec<u32> = m.mobs.iter().map(|o| o.id).collect();
    assert_eq!(imps.len(), 10);
    let mut h = inside_over(id, 1.5);
    assert_eq!(h.state.escort.allies.len(), 2);
    for i in &imps {
        assert!(assault_actions::up(&h.state, *i), "{i:#010x}");
    }
    h.summon_quest_spawns().unwrap();
    // The character fights an Imp near to death; the Immortals' blow
    // fells it, and the supply is theirs. (The Imp beside the start.)
    let target = imps[6];
    let mut round = crate::practice::Round::for_career(
        crate::practice::Opponent::Area(target),
        h.state.health.hp,
        h.state.career,
    )
    .unwrap();
    round.enemy_hp = 1;
    h.state.as_mut().practice = Some(round);
    let start = m.start.position;
    for _ in 0..30 * 60 {
        step_at(&mut h, start);
        if h.state.escort.ally_felled.is_some() {
            break;
        }
    }
    assert_eq!(h.state.escort.ally_felled, Some(target));
    h.state.as_mut().practice = None;
    assert!(assault_actions::defeated(h.state.as_mut(), target));
    assert_eq!(lines(&h).last(), Some(&asl::Event::Supply(false, 0, 1)));
    assert_eq!(h.state.escort.ally_felled, None);
    assert!(!assault_actions::up(&h.state, target));
    // The character's own: five, then the sixth wins.
    for (n, i) in imps[..5].iter().enumerate() {
        assert!(assault_actions::defeated(h.state.as_mut(), *i));
        assert_eq!(
            lines(&h).last(),
            Some(&asl::Event::Supply(true, n as u8 + 1, 1))
        );
    }
    assert!(!h.state.assault_run.unwrap().done);
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert!(h.state.warp_request.is_none());
    assert!(assault_actions::defeated(h.state.as_mut(), imps[5]));
    let seen = lines(&h);
    assert_eq!(
        &seen[seen.len() - 2..],
        &[asl::Event::Supply(true, 6, 1), asl::Event::Unlocked(id)]
    );
    // The race won, the Imps left count for nothing.
    assert!(!assault_actions::defeated(h.state.as_mut(), imps[7]));
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
    assert_eq!(
        h.state.assault.points(m.area),
        asl::completion_points(m.points, true, true)
    );
    assert!(h.state.assault.complete());
}

/// Supplies Recovery lost: the Immortals' sixth supply fails it at once
/// (100 points, and out).
#[test]
fn supplies_recovery_fails_when_the_immortals_win() {
    let m = asl::mission(6).unwrap();
    let mut h = inside(6);
    for o in &m.mobs[..6] {
        h.state.as_mut().escort.ally_felled = Some(o.id);
        assert!(assault_actions::defeated(h.state.as_mut(), o.id));
    }
    assert!(h.state.assault_run.unwrap().failed);
    let seen = lines(&h);
    assert_eq!(
        &seen[seen.len() - 2..],
        &[asl::Event::Supply(false, 0, 6), asl::Event::Failed]
    );
    step_at(&mut h, m.start.position);
    assert!(h.state.assault_run.is_none());
    assert_eq!(arrival(&h), Some(m.exit));
    assert_eq!(h.state.assault.points(m.area), asl::FAILURE_POINTS);
    assert!(h.state.assault.failed());
}

/// Supplies Recovery's end: once every Imp is felled a tie (five each) is
/// the Immortals'; the character's sixth with the last Imp wins.
#[test]
fn supplies_recovery_is_decided_when_the_imps_are_gone() {
    let m = asl::mission(6).unwrap();
    let ids: Vec<u32> = m.mobs.iter().map(|o| o.id).collect();
    // Five each: a tie, lost.
    let mut run = asl::Run::open(6);
    for (n, i) in ids.iter().enumerate() {
        let (e, met) = run.supply(*i, n % 2 == 0).unwrap();
        assert!(!met);
        if n < 9 {
            assert!(!run.failed, "{n}");
        } else {
            assert_eq!(e, asl::Event::Supply(false, 5, 5));
        }
    }
    assert!(run.failed && !run.done);
    // After the end, or not one of its Imps: nothing.
    assert!(run.supply(ids[0], true).is_none());
    let other = asl::mission(1).unwrap().mobs[0].id;
    assert!(asl::Run::open(6).supply(other, true).is_none());
    assert!(asl::Run::open(1).supply(other, true).is_none());
    // Five, four of theirs, then the sixth with the last Imp: won.
    let mut run = asl::Run::open(6);
    for (n, i) in ids.iter().enumerate() {
        let (_, met) = run.supply(*i, !(5..9).contains(&n)).unwrap();
        assert_eq!(met, n == 9, "{n}");
    }
    assert!(run.done && !run.failed);
    assert_eq!(run.supplies, (6, 4));
}

/// The Double Agent (the Training Grounds, rank 5, 30 minutes, 1,200
/// points): Isdebaaq gives its orders to a Corporal; inside, the 26 Qiqirn
/// Spies stand (placed by the table's rule) and the nine Puks as guards;
/// accusing a spy who is not the culprit says how far the culprit is and
/// costs 66 points; the culprit accused meets the objective, and the rune
/// pays the points less the false accusations'.
#[test]
fn the_double_agent_is_played() {
    let id = 15;
    let m = asl::mission(id).unwrap();
    assert!(!m.held);
    assert_eq!(
        (m.rank, m.level, m.minutes, m.points, m.progress),
        (5, 70, 30, 1200, 1)
    );
    // Offered by Isdebaaq to a Corporal.
    let area = asl::area_of(id).unwrap();
    let mut w = whitegate(70);
    sentries(&mut w);
    assert!(assault_actions::talk(w.state.as_mut(), RYTAAL));
    assert!(answer(&mut w, 268, 1));
    w.state
        .as_mut()
        .quest_log
        .give_key(asl::BADGES[usize::from(m.rank) - 2]);
    assert!(assault_actions::talk(w.state.as_mut(), area.commander));
    assert!(answer(&mut w, area.event, 1 | i32::from(id) << 4));
    assert_eq!(w.state.assault.mission(), id);
    assert!(w.state.quest_log.has_key(area.orders));

    let mut h = inside_banded(id);
    let mut run = h.state.assault_run.unwrap();
    run.vein = 7;
    h.state.as_mut().assault_run = Some(run);
    let culprit = run.culprit().unwrap();
    assert_eq!(culprit, m.finds[7].id);
    for f in &m.finds {
        let npc = h.state.npcs.iter().find(|n| n.id == f.id).unwrap();
        assert_eq!(
            (npc.name.as_str(), npc.pages[0].as_str()),
            ("Qiqirn Spy", asl::text::SUSPECT)
        );
    }
    for o in &m.mobs {
        assert_eq!((o.name, o.role), ("Puk", asl::Role::Guard));
        assert!(assault_actions::up(&h.state, o.id), "{:#010x}", o.id);
    }
    // Two wrong spies: each says how far the culprit is.
    for f in &m.finds[..2] {
        assert!(assault_actions::talk(h.state.as_mut(), f.id));
        let Some(asl::Event::Accused(who, Some(_))) = lines(&h).last().copied() else {
            panic!("{:#010x}", f.id);
        };
        assert_eq!(who, f.id);
        // Accused again: it has answered already.
        assert!(assault_actions::talk(h.state.as_mut(), f.id));
        let npc = h.state.npcs.iter().find(|n| n.id == f.id).unwrap();
        assert_eq!(npc.pages[0], asl::text::SUSPECT_DONE);
    }
    assert!(!h.state.assault_run.unwrap().done);
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert!(h.state.warp_request.is_none());
    // The culprit.
    assert!(assault_actions::talk(h.state.as_mut(), culprit));
    let seen = lines(&h);
    assert_eq!(
        &seen[seen.len() - 2..],
        &[asl::Event::Accused(culprit, None), asl::Event::Unlocked(id)]
    );
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
    assert_eq!(
        h.state.assault.points(m.area),
        asl::completion_points(1200 - 2 * asl::FALSE_ACCUSATION, true, true)
    );
    assert!(h.state.assault.complete());
}

/// The Double Agent failed by its time limit with the culprit at large:
/// 100 points, and out.
#[test]
fn the_double_agent_fails_in_time() {
    let m = asl::mission(15).unwrap();
    let mut h = inside_banded(15);
    let culprit = h.state.assault_run.unwrap().culprit().unwrap();
    let wrong = m.finds.iter().find(|f| f.id != culprit).unwrap();
    assert!(assault_actions::talk(h.state.as_mut(), wrong.id));
    for _ in 0..m.limit() {
        assault_actions::tick(h.state.as_mut());
    }
    assert_eq!(arrival(&h), Some(m.exit));
    assert!(h.state.assault.failed() && !h.state.assault.complete());
    assert_eq!(h.state.assault.points(m.area), asl::FAILURE_POINTS);
    assert!(lines(&h).contains(&asl::Event::Failed));
}

/// Operation: Snake Eyes (Periqia, rank 8, 30 minutes, 1,333 points): its
/// monsters placed by the table's rule; four Qutrubs, Merrow No.16,
/// Lamia No.14 and Lamia No.17 felled meet the objective, the Merrow
/// Shadowdancers counting for nothing; Lageegee gives the orders.
#[test]
fn operation_snake_eyes_is_played() {
    let m = asl::mission(38).unwrap();
    assert!(!m.held);
    assert_eq!(
        (m.rank, m.level, m.minutes, m.points, m.progress),
        (8, 70, 30, 1333, 7)
    );
    play_mission(38);
}

/// Operation: Snake Eyes failed by its time limit with Lamia No.17
/// standing: 100 points, and out.
#[test]
fn operation_snake_eyes_fails_in_time() {
    let m = asl::mission(38).unwrap();
    let mut h = inside(38);
    for o in m.mobs.iter().filter(|o| o.name != "Lamia No.17") {
        assert!(assault_actions::defeated(h.state.as_mut(), o.id));
    }
    assert!(!h.state.assault_run.unwrap().done);
    for _ in 0..m.limit() {
        assault_actions::tick(h.state.as_mut());
    }
    assert_eq!(arrival(&h), Some(m.exit));
    assert!(h.state.assault.failed() && !h.state.assault.complete());
    assert_eq!(h.state.assault.points(m.area), asl::FAILURE_POINTS);
    assert!(lines(&h).contains(&asl::Event::Failed));
}

/// Defuse the Threat (Periqia, rank 7, 30 minutes, 1,600 points): the 15
/// Qiqirn Mines, placed by the table's rule, defused; the seven Qiqirn
/// Miners stand as guards. Lageegee gives the orders to a Sergeant Major.
#[test]
fn defuse_the_threat_is_played() {
    let id = 37;
    let m = asl::mission(id).unwrap();
    assert!(!m.held);
    assert_eq!((m.rank, m.level, m.minutes, m.points), (7, 60, 30, 1600));
    assert_eq!((m.finds.len(), m.mobs.len()), (15, 7));
    let area = asl::area_of(id).unwrap();
    let mut w = whitegate(60);
    sentries(&mut w);
    assert!(assault_actions::talk(w.state.as_mut(), RYTAAL));
    assert!(answer(&mut w, 268, 1));
    w.state
        .as_mut()
        .quest_log
        .give_key(asl::BADGES[usize::from(m.rank) - 2]);
    assert!(assault_actions::talk(w.state.as_mut(), area.commander));
    assert!(answer(&mut w, area.event, 1 | i32::from(id) << 4));
    assert_eq!(w.state.assault.mission(), id);
    play_finds(
        id,
        asl::FindKind::Mine,
        asl::text::MINE,
        asl::text::MINE_DONE,
    );
}

#[test]
fn defuse_the_threat_fails_in_time() {
    finds_fail_in_time(37);
}

/// Wake the Puppet (Periqia, rank 9, 30 minutes, 1,200 points): six
/// Maymun automatons stand, placed by the table's rule; four woken meet
/// the objective. Lageegee gives the orders to a Second Lieutenant.
#[test]
fn wake_the_puppet_is_played() {
    let id = 39;
    let m = asl::mission(id).unwrap();
    assert!(!m.held);
    assert_eq!(
        (m.rank, m.level, m.minutes, m.points, m.progress),
        (9, 70, 30, 1200, 4)
    );
    assert_eq!(m.finds.len(), 6);
    assert!(m.mobs.is_empty());
    assert!(m.finds.iter().all(|f| f.kind == asl::FindKind::Puppet));
    let area = asl::area_of(id).unwrap();
    let mut w = whitegate(70);
    sentries(&mut w);
    assert!(assault_actions::talk(w.state.as_mut(), RYTAAL));
    assert!(answer(&mut w, 268, 1));
    w.state
        .as_mut()
        .quest_log
        .give_key(asl::BADGES[usize::from(m.rank) - 2]);
    assert!(assault_actions::talk(w.state.as_mut(), area.commander));
    assert!(answer(&mut w, area.event, 1 | i32::from(id) << 4));
    assert_eq!(w.state.assault.mission(), id);

    let mut h = inside_banded(id);
    for f in &m.finds {
        let npc = h.state.npcs.iter().find(|n| n.id == f.id).unwrap();
        assert_eq!(
            (npc.name.as_str(), npc.pages[0].as_str()),
            (f.name, asl::text::PUPPET)
        );
    }
    for f in &m.finds[..3] {
        assert!(assault_actions::talk(h.state.as_mut(), f.id));
        assert_eq!(lines(&h).last(), Some(&asl::Event::Found(f.id)));
        assert!(assault_actions::talk(h.state.as_mut(), f.id));
        let npc = h.state.npcs.iter().find(|n| n.id == f.id).unwrap();
        assert_eq!(npc.pages[0], asl::text::PUPPET_DONE);
    }
    assert!(!h.state.assault_run.unwrap().done);
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert!(h.state.warp_request.is_none());
    // The fourth (the last row's): the objective met.
    let fourth = m.finds[5].id;
    assert!(assault_actions::talk(h.state.as_mut(), fourth));
    let seen = lines(&h);
    assert_eq!(
        &seen[seen.len() - 2..],
        &[asl::Event::Found(fourth), asl::Event::Unlocked(id)]
    );
    assert!(assault_actions::talk(h.state.as_mut(), m.rune));
    assert_eq!(arrival(&h), Some(m.exit));
    assert_eq!(
        h.state.assault.points(m.area),
        asl::completion_points(m.points, true, true)
    );
    assert!(h.state.assault.complete());
}

/// Wake the Puppet failed by its time limit with three woken: 100 points,
/// and out.
#[test]
fn wake_the_puppet_fails_in_time() {
    let m = asl::mission(39).unwrap();
    let mut h = inside_banded(39);
    for f in &m.finds[..3] {
        assert!(assault_actions::talk(h.state.as_mut(), f.id));
    }
    assert!(!h.state.assault_run.unwrap().done);
    for _ in 0..m.limit() {
        assault_actions::tick(h.state.as_mut());
    }
    assert_eq!(arrival(&h), Some(m.exit));
    assert!(h.state.assault.failed() && !h.state.assault.complete());
    assert_eq!(h.state.assault.points(m.area), asl::FAILURE_POINTS);
    assert!(lines(&h).contains(&asl::Event::Failed));
}
