//! Chains of Promathia chapter 8 teleports (27N) through the ordinary
//! Interact command with no seeded completion: with the
//! `cop-teleports.rules` capability (the `cop-working-r16` shape) the line
//! runs from 1-1 to the finished Dawn, and every move between Sealion's Den,
//! Al'Taieu, the Grand Palace of Hu'Xzoi and The Garden of Ru'Hmet is taken
//! at a device: examining it leaves the host a one-way teleport request for
//! that passage's typed row, and each way in answers only once its step is
//! complete (7-5, 8-1, 8-2), as the 27J walking links did. Also: the r15
//! shape without devices or requests, the requests never saved and cleared
//! by restore, the on-foot refusals and the device rows. The host's own
//! carriage is covered in `world-host` (`cop_teleport_host_tests`).
//! Analytical fixtures: `cop_chapter_five_tests::place`, with the device
//! added at +4 Z.
use super::cop_bibiki_tests::{at_calm, r14, win, Fight};
use super::cop_chapter_eight_tests::{trio, EAST, IXZDEI, SOUTH, WEST};
use super::cop_chapter_five_tests::{fight, fixture, pages, place, send, Place};
use super::cop_chapters_six_seven_tests::open;
use super::cop_dawn_tests::settle;
use super::cop_three_paths_tests::with_paths;
use super::*;
use crate::cop_missions::{
    self as cm, DAWN_BATTLEFIELD, DAWN_ENTRANCE, IXGHRAH_BATTLEFIELD, IXGHRAH_ENTRANCE,
    IXZDEI_BATTLEFIELD, IXZDEI_ENTRANCE, TELEPORT_DEVICES, WARRIORS_PATH_BATTLEFIELD,
    WARRIORS_PATH_ENTRANCE,
};
use crate::mission_line as ml;
use crate::promathia_zones::{self as pz, ChapterEightPassage as C};

/// The r16 shape: r15 (every capability through Bibiki Bay and the Dawn
/// policy) plus the teleport policy.
fn r16(h: Authority) -> Authority {
    let mut h = r14(h);
    h.state.cop_teleports = true;
    h.refresh_task_pages();
    h
}
fn zone_place(area: u16) -> Place {
    match area {
        a if a == pz::SEALIONS_DEN.area => Place::Den,
        a if a == pz::AL_TAIEU.area => Place::AlTaieu,
        a if a == pz::GRAND_PALACE_OF_HU_XZOI.area => Place::HuXzoi,
        a if a == pz::GARDEN_OF_RU_HMET.area => Place::RuHmet,
        _ => unreachable!(),
    }
}
const DEVICE_AT: Vec3 = Vec3::new(0., 0., 4.);
/// Stand by `p`'s device (at +4 Z of its source zone) and examine it; the
/// request it leaves, if any.
fn examine(h: &mut Authority, p: C) -> Option<crate::teleport::Request> {
    place(h, zone_place(p.source_area()));
    let d = cm::teleport_device(p);
    h.state.npcs.push(Npc {
        id: d.id,
        name: d.name.into(),
        position: DEVICE_AT,
        pages: Vec::new(),
    });
    h.refresh_task_pages();
    h.state.player.position = Vec3::new(0., 0., 3.);
    assert!(send(h, Command::Interact), "{p:?} speaks");
    send(h, Command::CloseDialogue);
    h.state.teleport.clone()
}
/// `p`'s device does not answer: no request, its sealed line.
fn sealed(h: &mut Authority, p: C) {
    assert_eq!(examine(h, p), None, "{p:?} sealed");
    let line = cm::teleport_blocker(p, h.state.cop.completed()).unwrap();
    assert_eq!(pages(h, cm::teleport_device(p).id), [line]);
}
/// `p`'s device answers with exactly its passage's typed row; the host's
/// carriage (a fresh authority in the destination) is stood in for by
/// placing the player there.
fn carry(h: &mut Authority, p: C) {
    place(h, zone_place(p.source_area()));
    let before = h.checkpoint();
    let r = examine(h, p).unwrap_or_else(|| panic!("{p:?} answers"));
    let d = cm::teleport_device(p);
    assert_eq!(r, pz::chapter_eight_teleport(p, d.id, DEVICE_AT));
    assert_eq!(
        (r.scene, r.destination),
        (p.source_scene(), p.destination_scene())
    );
    assert_eq!(r.row, p.row());
    assert!(pages(h, d.id)[0].contains("carry you") || pages(h, d.id)[0].contains("send you"));
    // Nothing of the request is saved.
    place(h, zone_place(p.source_area()));
    assert_eq!(h.checkpoint(), before);
    h.state.teleport = None;
    place(h, zone_place(p.destination_area()));
}
/// A cold restore of `cp` standing in `at`, with the r16 catalog.
fn cold(cp: &Checkpoint, at: Place) -> Authority {
    let mut h = r16(with_paths(fixture(true, true)));
    place(&mut h, at);
    h.restore(cp.clone())
        .unwrap_or_else(|e| panic!("cold restore in {at:?}: {e}"));
    h
}

#[test]
fn promathia_walkthrough_one_one_to_the_finished_line_through_the_teleports() {
    let mut h = at_calm(r16);
    // 7-4 and 7-5 in the Den: Sueleen does not answer until 7-5 is won.
    sealed(&mut h, C::DenToAltaieu);
    for f in [Fight::Boggelmann, Fight::Cryptonberries, Fight::Dalham] {
        win(&mut h, f);
    }
    assert_eq!(h.state.cop.completed(), ml::WARRIORS_PATH);
    sealed(&mut h, C::DenToAltaieu);
    open(
        &mut h,
        Place::Den,
        WARRIORS_PATH_ENTRANCE.id,
        WARRIORS_PATH_BATTLEFIELD,
    );
    fight(&mut h, pz::TENZEN_FOES[0].id);
    assert_eq!(h.state.cop.completed(), ml::GARDEN_OF_ANTIQUITY);
    // Sueleen sends the player to Al'Taieu; the Updraft always answers.
    carry(&mut h, C::DenToAltaieu);
    assert!(examine(&mut h, C::AltaieuToDen).is_some());
    h.state.teleport = None;
    // 8-1: the Crystalline Field waits for the three trios.
    sealed(&mut h, C::AltaieuToPalace);
    trio(&mut h, 0, WEST);
    trio(&mut h, 1, SOUTH);
    sealed(&mut h, C::AltaieuToPalace);
    trio(&mut h, 2, EAST);
    assert_eq!(h.state.cop.completed(), ml::A_FATE_DECIDED);
    carry(&mut h, C::AltaieuToPalace);
    // 8-2: the Gate of the Gods waits for Ix'ghrah; the way out answers.
    sealed(&mut h, C::PalaceToGarden);
    assert!(examine(&mut h, C::PalaceToAltaieu).is_some());
    h.state.teleport = None;
    open(
        &mut h,
        Place::HuXzoi,
        IXGHRAH_ENTRANCE.id,
        IXGHRAH_BATTLEFIELD,
    );
    fight(&mut h, pz::IXGHRAH_FOES[0].id);
    assert_eq!(h.state.cop.completed(), ml::WHEN_ANGELS_FALL);
    carry(&mut h, C::PalaceToGarden);
    // 8-3 and 8-4 in Ru'Hmet; the line finishes.
    open(
        &mut h,
        Place::RuHmet,
        IXZDEI_ENTRANCE.id,
        IXZDEI_BATTLEFIELD,
    );
    for id in IXZDEI {
        fight(&mut h, id);
    }
    assert_eq!(h.state.cop.completed(), ml::DAWN);
    open(
        &mut h,
        Place::RuHmetDawn,
        DAWN_ENTRANCE.id,
        DAWN_BATTLEFIELD,
    );
    settle(&mut h);
    assert!(h.state.cop.finished());
    // The ways back, all the way to the Den, and in again.
    for p in [
        C::GardenToPalace,
        C::PalaceToAltaieu,
        C::AltaieuToDen,
        C::DenToAltaieu,
        C::AltaieuToPalace,
        C::PalaceToGarden,
    ] {
        carry(&mut h, p);
    }
    // The finished line Continues cold exactly, twice, in the r16 shape and
    // in the r15 shape (the teleports add nothing to a save).
    place(&mut h, Place::RuHmet);
    let done = h.checkpoint();
    let first = cold(&done, Place::RuHmet);
    assert_eq!(first.checkpoint(), done);
    assert_eq!(cold(&first.checkpoint(), Place::RuHmet).checkpoint(), done);
    let mut r15 = r14(with_paths(fixture(true, true)));
    place(&mut r15, Place::RuHmet);
    r15.restore(done.clone()).unwrap();
    assert_eq!(r15.checkpoint(), done);
}

#[test]
fn the_teleports_keep_the_walking_gates_and_refuse_the_walk() {
    // Each device answers on exactly the steps its 27J walking link opened.
    for p in C::ALL {
        let mut opened = 0;
        for done in 0..=ml::DAWN + 1 {
            let walk =
                pz::chapter_eight_passage_blocker(p.source_scene(), p.destination_scene(), done);
            assert_eq!(
                cm::teleport_blocker(p, done).is_some(),
                walk.is_some(),
                "{p:?} at {done}"
            );
            opened += u8::from(walk.is_none());
        }
        let expected = match p {
            C::DenToAltaieu => ml::DAWN + 1 - ml::WARRIORS_PATH,
            C::AltaieuToPalace => ml::DAWN + 1 - ml::GARDEN_OF_ANTIQUITY,
            C::PalaceToGarden => ml::DAWN + 1 - ml::A_FATE_DECIDED,
            _ => ml::DAWN + 2,
        };
        assert_eq!(opened, expected, "{p:?}");
        // On foot every direction is refused with the teleports, and never
        // by them without (the r15 shape keeps its walking links).
        assert!(pz::chapter_eight_teleport_blocker(
            p.source_scene(),
            p.destination_scene(),
            true,
            false
        )
        .is_some());
        assert!(pz::chapter_eight_teleport_blocker(
            p.source_scene(),
            p.destination_scene(),
            false,
            false
        )
        .is_none());
    }
    // Only chapter 8 passages are refused.
    let b = pz::BibikiPassage::ALL[0];
    assert!(pz::chapter_eight_teleport_blocker(
        b.source_scene(),
        b.destination_scene(),
        true,
        false
    )
    .is_none());
    // The device rows: one per passage, owned identity ranges, apart from
    // every actor and walking plane.
    cm::validate_teleports().unwrap();
    for (p, d) in C::ALL.into_iter().zip(TELEPORT_DEVICES) {
        assert_eq!(cm::teleport_passage(d.scene, d.id), Some(p));
        assert_eq!(cm::teleport_device(p), d);
        assert_eq!(cm::teleport_passage(d.scene ^ 1, d.id), None);
    }
}

#[test]
fn without_the_policy_no_device_answers_and_requests_never_outlive_a_restore() {
    // The r15 shape: a device actor (were one present) has no pages, so it
    // cannot be addressed, and leaves no request.
    let mut h = at_calm(r14);
    place(&mut h, Place::Den);
    let d = cm::teleport_device(C::DenToAltaieu);
    h.state.npcs.push(Npc {
        id: d.id,
        name: d.name.into(),
        position: DEVICE_AT,
        pages: Vec::new(),
    });
    h.refresh_task_pages();
    h.state.player.position = Vec3::new(0., 0., 3.);
    assert!(pages(&h, d.id).is_empty());
    assert!(!send(&mut h, Command::Interact));
    assert_eq!(h.state.teleport, None);
    // Without chapter 8 (r11 shape) the policy itself is inert.
    let mut early = with_paths(fixture(true, true));
    early.state.cop_teleports = true;
    early.refresh_task_pages();
    assert!(!super::cop_actions::reach(&early.state).teleports());
    // The r16 shape: the request is live only in the session. A restore
    // (a cold Continue) clears it, even mid-dialogue.
    let mut h = r16(with_paths(fixture(true, true)));
    let mut walk = at_calm(r16);
    for f in [Fight::Boggelmann, Fight::Cryptonberries, Fight::Dalham] {
        win(&mut walk, f);
    }
    open(
        &mut walk,
        Place::Den,
        WARRIORS_PATH_ENTRANCE.id,
        WARRIORS_PATH_BATTLEFIELD,
    );
    fight(&mut walk, pz::TENZEN_FOES[0].id);
    place(&mut walk, Place::Den);
    let cp = walk.checkpoint();
    place(&mut h, Place::Den);
    h.restore(cp.clone()).unwrap();
    assert!(examine(&mut h, C::DenToAltaieu).is_some());
    h.restore(cp.clone()).unwrap();
    assert_eq!(h.state.teleport, None);
    place(&mut h, Place::Den);
    let d = cm::teleport_device(C::DenToAltaieu);
    h.state.npcs.push(Npc {
        id: d.id,
        name: d.name.into(),
        position: DEVICE_AT,
        pages: Vec::new(),
    });
    h.refresh_task_pages();
    h.state.player.position = Vec3::new(0., 0., 3.);
    assert!(send(&mut h, Command::Interact));
    assert!(h.state.teleport.is_some(), "left while the page is open");
    h.restore(cp.clone()).unwrap();
    assert_eq!(h.state.teleport, None);
    assert_eq!(h.checkpoint(), cp);
    // The trusted cancellation the host uses for a lapsed request.
    assert!(examine(&mut h, C::DenToAltaieu).is_some());
    h.clear_teleport();
    assert_eq!(h.state.teleport, None);
}
