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
                [x - 600., y, z - 600.],
                [x + 600., y, z + 600.],
                [x + 600., y, z - 600.],
            ],
            [
                [x - 600., y, z - 600.],
                [x - 600., y, z + 600.],
                [x + 600., y, z + 600.],
            ],
        ]),
        Vec2::new(spawn.x, spawn.z),
        scene,
        area,
    )
    .unwrap();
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
    // Escort Professor Chanoix (3) is not carried: the tag is kept.
    assert!(answer(&mut h, 273, 1 | 3 << 4));
    assert!(h.state.quest_log.has_key(asl::ID_TAG));
    assert_eq!(h.state.assault.mission(), 0);
    assert_eq!(lines(&h).last(), Some(&asl::Event::NotCarried));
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
    assert_eq!(h.state.assault_run, Some(asl::Run::open(1)));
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
    assert_eq!(c.state.assault_run, Some(asl::Run::open(id)));

    // Inside.
    let mut h = host(m.zone, m.rune_at, level);
    let st = h.state.as_mut();
    st.assault = c.state.assault;
    st.assault_run = c.state.assault_run;
    for o in &m.mobs {
        assert!(assault_actions::up(&h.state, o.id), "{:#010x}", o.id);
    }
    // Another mission's monsters do not stand.
    let other = asl::tables().missions.iter().find(|o| o.id != id).unwrap();
    assert_ne!(other.mobs[0].id, m.mobs[0].id);
    assert!(!assault_actions::up(&h.state, other.mobs[0].id));
    let (targets, guards): (Vec<_>, Vec<_>) = m.mobs.iter().partition(|o| o.role.counts());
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

/// Excavation Duty (Lebros Cavern, rank 1): the five Brittle Rocks; the
/// Qiqirns and Volcanic Bombs do not count. Famad gives the orders, Waudeen
/// the armband, the Halvung Staging Point's seal leads in.
#[test]
fn excavation_duty_is_played() {
    play_mission(21);
}

/// Preemptive Strike (the Mamool Ja Training Grounds, rank 2): the 13
/// Mamool Ja Executioners; the Puk Executioners do not count. Isdebaaq
/// gives the orders to a Private First Class, Daswil the armband, the Mamool
/// Ja Staging Point's seal leads in.
#[test]
fn preemptive_strike_is_played() {
    play_mission(12);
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
