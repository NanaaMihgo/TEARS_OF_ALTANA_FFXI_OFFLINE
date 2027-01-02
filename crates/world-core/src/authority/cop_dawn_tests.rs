//! Chains of Promathia 8-4 Dawn (27K) through the ordinary Interact command
//! with no seeded completion: 1-1 to 8-3 as in 27J (every fight real), then
//! Dawn as a labelled **authored outcome** at The Garden of Ru'Hmet's Cermet
//! Portal (a session actor added with the `cop-dawn.rules` capability): the
//! first examine opens the record, the second records the win, which
//! completes 8-4 and the line. Also: knockout and time losses, wrong order,
//! policy-off and r12-catalog refusals, cold Continues of the open and the
//! finished records, and the Zilart epilogue left untouched. Analytical
//! fixtures: `cop_chapter_five_tests::place` (the portal at +4 Z in
//! [`Place::RuHmetDawn`]).
use super::cop_chapter_eight_tests::{
    at_eight_one, cold as cold_r12, one_tick_left, trio, visible, with_eight, EAST, IXZDEI, SOUTH,
    WEST,
};
use super::cop_chapter_five_tests::{
    field_logs, fight, fixture, mission_logs, pages, place, rested, Place,
};
use super::cop_chapters_six_seven_tests::{open, use_at, with_six};
use super::cop_three_paths_tests::{status, with_paths};
use super::test_walks::walked;
use super::*;
use crate::battlefield::{Event, Ledger, Outcome};
use crate::cop_missions::{
    DAWN, DAWN_BATTLEFIELD, DAWN_ENTRANCE, DAWN_LOG, DAWN_NOTE, DAWN_POINTER, IXGHRAH_BATTLEFIELD,
    IXGHRAH_ENTRANCE, IXZDEI_BATTLEFIELD, IXZDEI_ENTRANCE,
};
use crate::mission_line::{self as ml, Promathia};
use crate::promathia_zones as pz;

const PORTAL: u32 = DAWN_ENTRANCE.id;

/// The r13 shape: every earlier capability and the Dawn policy.
pub(super) fn with_dawn(mut h: Authority) -> Authority {
    h.state.cop_dawn = true;
    h.refresh_task_pages();
    h
}

/// A cold restore of `cp` standing in `at`, with the r13 catalog.
fn cold(cp: &Checkpoint, at: Place) -> Authority {
    let mut h = with_dawn(with_eight(with_six(with_paths(fixture(true, true)))));
    place(&mut h, at);
    h.restore(cp.clone())
        .unwrap_or_else(|e| panic!("cold restore in {at:?}: {e}"));
    h
}

/// 8-1 to 8-3 from the 8-1 start, every fight real (the 27J walk).
pub(super) fn through_eight_three(h: &mut Authority) {
    trio(h, 0, WEST);
    trio(h, 1, SOUTH);
    trio(h, 2, EAST);
    assert_eq!(h.state.cop.completed(), ml::A_FATE_DECIDED);
    open(h, Place::HuXzoi, IXGHRAH_ENTRANCE.id, IXGHRAH_BATTLEFIELD);
    fight(h, pz::IXGHRAH_FOES[0].id);
    open(h, Place::RuHmet, IXZDEI_ENTRANCE.id, IXZDEI_BATTLEFIELD);
    for id in IXZDEI {
        fight(h, id);
    }
    assert_eq!(h.state.cop.completed(), DAWN);
}

/// 1-1 to 8-3 unseeded in the r13 catalog: the line is at 8-4 Dawn.
fn at_dawn() -> Authority {
    walked!("at_dawn", || {
        let mut h = with_dawn(at_eight_one());
        through_eight_three(&mut h);
        h
    })
}

fn last_line(h: &Authority) -> String {
    // re846: a title earned follows the line it is earned by.
    h.state
        .battle
        .entries()
        .iter()
        .rev()
        .find(|e| !e.kind.is_award())
        .unwrap()
        .kind
        .line()
}

/// The second examine: the authored win completes Dawn and the line.
pub(super) fn settle(h: &mut Authority) {
    assert!(pages(h, PORTAL)[1].contains("authored outcome, not a simulated battle"));
    use_at(h, PORTAL);
    assert!(h.state.cop_battlefields.won(DAWN_BATTLEFIELD));
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(h.state.cop.completed(), DAWN + 1);
    assert!(h.state.cop.finished());
    assert_eq!(mission_logs(h).last(), Some(&DAWN));
    let log = last_line(h);
    assert!(
        log.contains("Dawn complete") && log.contains(DAWN_LOG),
        "{log}"
    );
    assert_eq!(
        field_logs(h).last(),
        Some(&(DAWN_BATTLEFIELD as u8, Event::Won))
    );
    let won = h
        .state
        .battle
        .entries()
        .iter()
        .rev()
        .filter(|e| !e.kind.is_award())
        .nth(1)
        .unwrap()
        .kind
        .line();
    assert!(
        won.contains("Dawn (authored outcome): victory. Authored outcome"),
        "{won}"
    );
}

#[test]
fn promathia_walkthrough_one_one_to_dawn_complete_with_dawn_authored() {
    let mut h = at_dawn();
    let zilart = h.checkpoint();
    assert_eq!(status(&h), "Chains of Promathia: Dawn.");
    // The Particle Gate points the way; the portal names the outcome as
    // authored before anything opens.
    place(&mut h, Place::RuHmetDawn);
    assert_eq!(pages(&h, IXZDEI_ENTRANCE.id).last().unwrap(), DAWN_POINTER);
    assert!(pages(&h, PORTAL)[1].contains("Its outcome is authored"));
    // First examine: the record opens (index 23, wide layout); no opponent
    // wakes and the log says it is a battlefield entry.
    open(&mut h, Place::RuHmetDawn, PORTAL, DAWN_BATTLEFIELD);
    assert_eq!(visible(&h, &IXZDEI), [false; 4]);
    assert_eq!(h.state.cop.completed(), DAWN);
    let mid = h.checkpoint();
    let wide = mid.cop_battlefields.encode().unwrap();
    assert_eq!(&wide[..8], b"FFXIBCF3");
    assert_eq!(
        u32::from_le_bytes(wide[8..12].try_into().unwrap()),
        0x7f_ffff
    );
    let packed = u32::from_le_bytes(wide[12..16].try_into().unwrap());
    assert_eq!(packed >> 26, DAWN_BATTLEFIELD as u32 + 1);
    assert_eq!((packed >> 18) & 0xff, 0, "no opponent to defeat");
    // Cold Continue while open: exact twice, the same bytes, and it settles.
    let mut c = cold(&mid, Place::RuHmetDawn);
    assert_eq!(c.checkpoint(), mid);
    assert_eq!(c.checkpoint().cop_battlefields.encode().unwrap(), wide);
    assert_eq!(cold(&c.checkpoint(), Place::RuHmetDawn).checkpoint(), mid);
    for x in [&mut h, &mut c] {
        settle(x);
    }
    assert_eq!(h.state.cop, c.state.cop);
    assert_eq!(h.state.cop_battlefields, c.state.cop_battlefields);
    assert_eq!(
        status(&h),
        "Chains of Promathia: every mission is complete (Dawn was an authored outcome)."
    );
    assert!(pages(&h, PORTAL)[1].contains("Chains of Promathia is complete"));
    // Finished: every one of the 24 battlefields won, nothing open, no key
    // item added, and the Zilart record untouched.
    let done = h.checkpoint();
    let fields = done.cop_battlefields.encode().unwrap();
    assert_eq!(
        u32::from_le_bytes(fields[8..12].try_into().unwrap()),
        0xff_ffff
    );
    assert_eq!(u32::from_le_bytes(fields[12..16].try_into().unwrap()), 0);
    assert_eq!(done.key_items, zilart.key_items);
    assert_eq!(done.zilart, zilart.zilart);
    assert_eq!(done.battlefields, zilart.battlefields);
    assert_eq!(
        done.zilart.encode().unwrap(),
        zilart.zilart.encode().unwrap()
    );
    // Nothing reopens: the portal and every earlier entrance stay shut.
    use_at(&mut h, PORTAL);
    use_at(&mut h, IXZDEI_ENTRANCE.id);
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(h.checkpoint().cop, done.cop);
    // Cold Continue of the finished line: exact twice, same bytes.
    let first = cold(&done, Place::RuHmetDawn);
    assert_eq!(first.checkpoint(), done);
    assert_eq!(
        first.checkpoint().cop.encode().unwrap(),
        done.cop.encode().unwrap()
    );
    assert_eq!(
        first.checkpoint().cop_battlefields.encode().unwrap(),
        fields
    );
    assert_eq!(cold(&first.checkpoint(), Place::RuHmet).checkpoint(), done);
}

#[test]
fn dawn_is_lost_by_knockout_or_time_and_settled_on_retry() {
    let mut h = at_dawn();
    open(&mut h, Place::RuHmetDawn, PORTAL, DAWN_BATTLEFIELD);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(
        field_logs(&h).last(),
        Some(&(DAWN_BATTLEFIELD as u8, Event::Fell))
    );
    assert!(!h.state.cop_battlefields.won(DAWN_BATTLEFIELD));
    assert_eq!(h.state.cop.completed(), DAWN);
    rested(&mut h);
    open(&mut h, Place::RuHmetDawn, PORTAL, DAWN_BATTLEFIELD);
    one_tick_left(&mut h);
    assert_eq!(
        field_logs(&h).last(),
        Some(&(DAWN_BATTLEFIELD as u8, Event::TimedOut))
    );
    assert!(last_line(&h).contains("examine the Cermet Portal"));
    assert_eq!(h.state.cop.completed(), DAWN);
    // After a loss the next examine enters again (it does not settle).
    open(&mut h, Place::RuHmetDawn, PORTAL, DAWN_BATTLEFIELD);
    assert_eq!(h.state.cop.completed(), DAWN);
    settle(&mut h);
}

#[test]
fn dawn_opens_only_in_order() {
    // Before 8-3 is complete the portal is dark and opens nothing, even with
    // the Dawn policy.
    let mut h = with_dawn(at_eight_one());
    place(&mut h, Place::RuHmetDawn);
    assert!(pages(&h, PORTAL)[0].contains("dark and cold"));
    use_at(&mut h, PORTAL);
    use_at(&mut h, PORTAL);
    assert_eq!(h.state.cop_battlefields.active(), None);
    trio(&mut h, 0, WEST);
    trio(&mut h, 1, SOUTH);
    trio(&mut h, 2, EAST);
    open(
        &mut h,
        Place::HuXzoi,
        IXGHRAH_ENTRANCE.id,
        IXGHRAH_BATTLEFIELD,
    );
    fight(&mut h, pz::IXGHRAH_FOES[0].id);
    // At 8-3, with the Burning Circle open, the portal neither opens nor
    // settles anything, and 8-3 cannot be skipped through it.
    open(
        &mut h,
        Place::RuHmet,
        IXZDEI_ENTRANCE.id,
        IXZDEI_BATTLEFIELD,
    );
    place(&mut h, Place::RuHmetDawn);
    let before = h.checkpoint();
    assert!(pages(&h, PORTAL)[0].contains("dark and cold"));
    use_at(&mut h, PORTAL);
    use_at(&mut h, PORTAL);
    assert_eq!(
        h.state.cop_battlefields.active_index(),
        Some(IXZDEI_BATTLEFIELD)
    );
    assert_eq!(h.state.cop, before.cop);
    for id in IXZDEI {
        fight(&mut h, id);
    }
    // At Dawn the authored outcome cannot be reached through the Burning
    // Circle's gate, nor through the shared victory path.
    place(&mut h, Place::RuHmetDawn);
    use_at(&mut h, IXZDEI_ENTRANCE.id);
    assert_eq!(h.state.cop_battlefields.active(), None);
    super::cop_actions::defeat(&mut h.state, IXZDEI[0]).unwrap();
    assert_eq!(h.state.cop.completed(), DAWN);
    // The first examine only opens; the second settles.
    open(&mut h, Place::RuHmetDawn, PORTAL, DAWN_BATTLEFIELD);
    assert_eq!(h.state.cop.completed(), DAWN);
    settle(&mut h);
    // A tampered save with Dawn won but the line short of it, or Dawn open
    // after it, is refused even in r13.
    let done = h.checkpoint();
    let mut early = done.clone();
    early.cop = before.cop;
    let mut open_late = done.clone();
    let mut b = open_late.cop_battlefields.encode().unwrap();
    b[8..12].copy_from_slice(&0x7f_ffffu32.to_le_bytes());
    b[12..16].copy_from_slice(&((DAWN_BATTLEFIELD as u32 + 1) << 26 | 60).to_le_bytes());
    open_late.cop_battlefields = Ledger::decode(&b).unwrap();
    for bad in [early, open_late] {
        let mut refuse = with_dawn(with_eight(with_six(with_paths(fixture(true, true)))));
        place(&mut refuse, Place::RuHmetDawn);
        let untouched = refuse.checkpoint();
        assert!(refuse.restore(bad).is_err());
        assert_eq!(refuse.checkpoint(), untouched);
    }
}

#[test]
fn dawn_needs_the_policy_and_the_dawn_catalog() {
    // The r12 catalog: the line keeps the 27J stop at Dawn with its text;
    // the portal (even if it were present) neither speaks nor opens.
    let mut r12 = at_eight_one();
    through_eight_three(&mut r12);
    let s = status(&r12);
    assert!(
        s.contains("Dawn (unavailable)") && s.contains(DAWN_NOTE),
        "{s}"
    );
    place(&mut r12, Place::RuHmetDawn);
    assert!(pages(&r12, PORTAL).is_empty());
    assert_eq!(pages(&r12, IXZDEI_ENTRANCE.id).last().unwrap(), DAWN_NOTE);
    use_at(&mut r12, PORTAL);
    use_at(&mut r12, PORTAL);
    assert_eq!(r12.state.cop_battlefields.active(), None);
    assert_eq!(r12.state.cop.completed(), DAWN);
    // That r12 stop restores in both shapes; in r13 Dawn is played.
    let stop = r12.checkpoint();
    assert_eq!(cold_r12(&stop, Place::RuHmet).checkpoint(), stop);
    let mut played = cold(&stop, Place::RuHmetDawn);
    assert_eq!(status(&played), "Chains of Promathia: Dawn.");
    open(&mut played, Place::RuHmetDawn, PORTAL, DAWN_BATTLEFIELD);
    let open_save = played.checkpoint();
    settle(&mut played);
    let done = played.checkpoint();
    // Saves with Dawn open or complete need the Dawn catalog and the
    // policy; refusals change nothing, and each restores in r13.
    for cp in [open_save, done] {
        let r12 = || {
            let mut h = with_eight(with_six(with_paths(fixture(true, true))));
            place(&mut h, Place::RuHmet);
            h
        };
        let mut off = with_dawn(with_eight(with_six(with_paths(fixture(true, true)))));
        off.state.cop_available = false;
        for mut refuse in [r12(), off, fixture(true, true), fixture(false, false)] {
            let untouched = refuse.checkpoint();
            let error = refuse.restore(cp.clone()).unwrap_err();
            assert!(!error.is_empty());
            assert_eq!(refuse.checkpoint(), untouched);
        }
        assert_eq!(cold(&cp, Place::RuHmetDawn).checkpoint(), cp);
    }
    // r12's refusal names the Dawn policy.
    let mut h = with_eight(with_six(with_paths(fixture(true, true))));
    place(&mut h, Place::RuHmet);
    assert!(h
        .restore(played.checkpoint())
        .unwrap_err()
        .contains("Dawn policy"));
    // The builder needs chapter 8 and the policy, before creation only.
    assert!(with_six(with_paths(fixture(true, true)))
        .with_cop_dawn(true)
        .is_err_and(|e| e.contains("before creation") || e.contains("chapters 1 to 8")));
    let mut off = with_eight(with_six(with_paths(fixture(true, true))));
    off.state.cop_available = false;
    assert!(off.with_cop_dawn(true).is_err());
    // Policy off at Dawn: no pages, nothing opens.
    let mut off = at_dawn();
    off.state.cop_available = false;
    place(&mut off, Place::RuHmetDawn);
    assert!(pages(&off, PORTAL).is_empty());
    use_at(&mut off, PORTAL);
    assert_eq!(off.state.cop_battlefields.active(), None);
    assert_eq!(off.state.cop.completed(), DAWN);
}

/// The Garden of Ru'Hmet holds some 420 monsters: its mission points join them
/// however many there are.
#[test]
fn a_crowd_of_monsters_leaves_room_for_the_mission_points() {
    use crate::area::{Actor, Binding, Definition, Role, MAX_ACTORS};
    let z = pz::GARDEN_OF_RU_HMET;
    let world = crate::collision::CollisionWorld::new([
        [[-900., 0., -900.], [900., 0., 900.], [900., 0., -900.]],
        [[-900., 0., -900.], [-900., 0., 900.], [900., 0., 900.]],
    ]);
    let crowd = (1..MAX_ACTORS as u32)
        .map(|n| Actor {
            id: 0x0102_3000 + n,
            source_row: n,
            name: "Aw'aern".into(),
            home: Vec3::new((n % 32) as f32 * 4. - 800., 0., (n / 32) as f32 * 4. - 800.),
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        })
        .filter(|a| crate::story_beats::actors(z.area).all(|(id, _, _)| id != a.id))
        .collect::<Vec<_>>();
    assert!(crowd.len() > 490);
    let spawn = Vec3::new(0., 0., 300.);
    let binding = Binding {
        scene: z.scene,
        area_ordinal: z.area,
        entity_slot: 6720 + u32::from(z.area),
        entity_source: 91,
        area_source: 92,
    };
    let area = Definition::new_with_spawn(binding, crowd, spawn).unwrap();
    let h = Authority::new_area(world, spawn.xz(), z.scene, std::sync::Arc::new(area)).unwrap();
    for (id, name, _) in crate::story_beats::actors(z.area) {
        assert!(h.state.npcs.iter().any(|n| n.id == id), "{name} ({id:#x})");
    }
}

#[test]
fn the_dawn_capability_adds_the_portal_on_supported_floor_only() {
    use crate::area::{Binding, Definition};
    use crate::collision::CollisionWorld;
    let z = pz::GARDEN_OF_RU_HMET;
    let floor = |y: f32| {
        CollisionWorld::new([
            [[-460., y, 330.], [-380., y, 400.], [-380., y, 330.]],
            [[-460., y, 330.], [-460., y, 400.], [-380., y, 400.]],
        ])
    };
    let build = |y: f32| {
        let world = floor(y);
        let spawn = Vec3::new(-420., y, 340.);
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: 6720 + u32::from(z.area),
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                spawn,
            )
            .unwrap(),
        );
        Authority::new_area(world, spawn.xz(), z.scene, area)
            .unwrap()
            .with_character_storage()
            .unwrap()
            .with_zilart_content(true)
            .unwrap()
            .with_cop_content(true)
            .unwrap()
            .with_cop_spires(true)
            .unwrap()
            .with_cop_chapter_two(true)
            .unwrap()
            .with_cop_chapter_three(true)
            .unwrap()
            .with_cop_chapter_four(true)
            .unwrap()
            .with_cop_chapter_five(true)
            .unwrap()
            .with_cop_louverance(true)
            .unwrap()
            .with_cop_three_paths(true)
            .unwrap()
            .with_cop_chapters_six_seven(true)
            .unwrap()
    };
    // Without chapter 8 the Dawn capability is refused; off, the portal says
    // nothing.
    assert!(build(0.)
        .with_cop_dawn(true)
        .is_err_and(|e| e.contains("chapters 1 to 8")));
    let off = build(0.).with_cop_chapter_eight(true).unwrap();
    let silent = |n: &super::Npc| n.id != PORTAL || n.pages.is_empty();
    assert!(off.state.npcs.iter().all(silent));
    // On: the Cermet Portal joins the loaded Ru'Hmet on its floor, drawn as
    // an object session actor; without floor there it is refused.
    let on = build(0.)
        .with_cop_chapter_eight(true)
        .unwrap()
        .with_cop_dawn(true)
        .unwrap();
    let portal = on.state.npcs.iter().find(|n| n.id == PORTAL).unwrap();
    // It stands where the mission's fight has it (`crate::story_beats`).
    let area = on.state.area.as_ref().unwrap().binding().area_ordinal;
    let (_, _, at) = crate::story_beats::actors(area)
        .find(|a| a.0 == PORTAL)
        .unwrap();
    assert_eq!(portal.position, at.with_y(DAWN_ENTRANCE.home.y));
    assert_eq!(
        crate::session_actors::presentation_kind(on.state.area.as_deref(), PORTAL),
        Some(crate::session_actors::SessionKind::Object)
    );
    assert!(build(5.)
        .with_cop_chapter_eight(true)
        .unwrap()
        .with_cop_dawn(true)
        .is_err_and(|e| e.contains("Cermet Portal")));
    let _ = (Promathia, Outcome::Won);
}
