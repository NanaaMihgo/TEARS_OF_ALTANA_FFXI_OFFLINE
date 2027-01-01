//! Treasures of Aht Urhgan 28F (the `toau-working-r7` shape) through the
//! ordinary Interact and combat commands with no seeded completion: the
//! line from mission 1 to the Puppet in Peril stop, with 13 Lost Kingdom's
//! Jazaraat, 15 The Black Coffin's crew and 22 Shield of Diplomacy's
//! Khimaira 13 fought (the last won, lost by knockout and by time). Also
//! wrong order, the r6 shape, earlier shapes and policy-off refusals,
//! tampered records and cold Continues (mid-fight included).
//!
//! Analytical fixtures on the 28E pattern: each scene's speakers stand at
//! +2 X, -2 X and -4 Z, a battlefield device (Jazaraat's Headstone, the
//! Cutter, the Decorative Bronze Gate) after them with its opponent at
//! +10 Z, and a Great Ameretat at +10 Z in Aydeewa. The capabilities are set
//! on the created state; the walks are exercised by `walk_route` on the
//! staged bundles and by the stage baker.
use super::cop_chapter_five_tests::{engage, fight, rested};
use super::*;
use crate::battlefield::{Event, Ledger};
use crate::mission_line::{self as ml, AhtUrhgan};
use crate::toau_chapter_four as ch4;
use crate::toau_chapter_three as ch3;
use crate::toau_chapter_two as ch2;
use crate::toau_missions as tm;

const JAZARAAT: u32 = ch2::JAZARAAT_FOES[0].id;
const CREW: u32 = ch3::BLACK_COFFIN_FOES[0].id;
const KHIMAIRA: u32 = ch4::SHIELD_FOES[0].id;
/// Where each speaker of a scene stands, and where the player stands to
/// talk to it.
const SPOTS: [(Vec3, Vec3); 4] = [
    (Vec3::new(2., 0., 0.), Vec3::new(1., 0., 0.)),
    (Vec3::new(-2., 0., 0.), Vec3::new(-1., 0., 0.)),
    (Vec3::new(0., 0., -4.), Vec3::new(0., 0., -3.)),
    (Vec3::new(0., 0., 4.), Vec3::new(0., 0., 3.)),
];

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

fn ameretat() -> crate::zilart_zones::Hostile {
    *ch2::AYDEEWA_HOSTILES
        .iter()
        .find(|h| ch2::acid_source(crate::landscapes::AYDEEWA_SUBTERRANE, h.id))
        .expect("a Great Ameretat")
}

/// The speakers of `scene` (each stage's actor, in step order, once), then
/// its battlefield device.
fn speakers(scene: u64) -> Vec<(u32, u32, &'static str)> {
    let mut out: Vec<(u32, u32, &'static str)> = Vec::new();
    let named = |id: u32| -> (u32, &'static str) {
        crate::aht_urhgan_zones::WHITEGATE_RESIDENTS
            .iter()
            .chain(&crate::aht_urhgan_zones::BHAFLAU_RESIDENTS)
            .chain(&ch2::NASHMAU_RESIDENTS)
            .chain(&ch2::ALZADAAL_RESIDENTS)
            .find(|r| r.id == id)
            .map(|r| (r.row, r.name))
            .or_else(|| {
                tm::SESSION_SPEAKERS
                    .iter()
                    .chain(&ch3::SESSION_SPEAKERS)
                    .chain(&ch4::SESSION_SPEAKERS)
                    .find(|a| a.id == id)
                    .map(|a| (a.row, a.name))
            })
            .unwrap()
    };
    // The 28G stages (the Cutter's) are not staged in this shape.
    for s in tm::STAGES
        .iter()
        .filter(|s| s.scene == scene && s.step < ml::PUPPET_IN_PERIL)
    {
        if out.iter().all(|(id, ..)| *id != s.actor) {
            let (row, name) = named(s.actor);
            out.push((s.actor, row, name));
        }
    }
    let device = if scene == tm::CAEDARVA_SCENE {
        Some(ch2::HEADSTONE)
    } else if scene == tm::ARRAPAGO_SCENE {
        Some(ch3::CUTTER)
    } else if scene == tm::NAVUKGO_SCENE {
        Some(ch4::BRONZE_GATE)
    } else {
        None
    };
    if let Some(d) = device {
        out.push((d.id, d.row, d.name));
    }
    assert!(out.len() <= SPOTS.len());
    out
}

/// Stand in `scene`: its speakers at their spots, its hostile at +10 Z.
fn place(h: &mut Authority, scene: u64) {
    use crate::area::{Actor, Binding, Definition, Role};
    let ordinal = crate::aht_urhgan_zones::zone_by_scene(scene)
        .map(|z| z.area)
        .unwrap_or(if scene == tm::CHATEAU_SCENE {
            tm::CHATEAU_AREA
        } else {
            crate::cop_missions::RULUDE_AREA
        });
    let binding = Binding {
        scene,
        area_ordinal: ordinal,
        ..h.state.area.as_ref().unwrap().binding()
    };
    let actor = |id: u32, row: u32, name: &str, home: Vec3, role| Actor {
        id,
        source_row: row,
        name: name.into(),
        home,
        radius: 0.3,
        height: 1.8,
        role,
    };
    let mut population = speakers(scene)
        .into_iter()
        .zip(SPOTS)
        .map(|((id, row, name), (home, _))| actor(id, row, name, home, Role::Interactable))
        .collect::<Vec<_>>();
    let foe = if scene == tm::CAEDARVA_SCENE {
        Some(ch2::JAZARAAT_FOES[0])
    } else if scene == tm::ARRAPAGO_SCENE {
        Some(ch3::BLACK_COFFIN_FOES[0])
    } else if scene == tm::NAVUKGO_SCENE {
        Some(ch4::SHIELD_FOES[0])
    } else if scene == tm::AYDEEWA_SCENE {
        Some(ameretat())
    } else {
        None
    };
    if let Some(f) = foe {
        population.push(actor(
            f.id,
            f.row,
            f.name,
            Vec3::new(0., 0., 10.),
            Role::Hostile,
        ));
    }
    let area =
        std::sync::Arc::new(Definition::new_with_spawn(binding, population, Vec3::ZERO).unwrap());
    h.state.npcs = area
        .actors()
        .iter()
        .map(|a| Npc {
            id: a.id,
            name: a.name.clone(),
            position: a.home,
            pages: vec!["Hello.".into()],
        })
        .collect();
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
    h.state.area = Some(area);
    h.state.practice = None;
    h.state.player.position = Vec3::ZERO;
    h.state.conversation.close();
    h.refresh_task_pages();
}

/// The 28F shape (`chapter_four`), or the 28E (`toau-working-r6`) shape.
fn fixture(chapter_four: bool) -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.toau_available = true;
    h.state.toau_missions = true;
    h.state.toau_chapter_one = true;
    h.state.toau_chapter_two = true;
    h.state.toau_chapter_three = true;
    h.state.toau_chapter_four = chapter_four;
    place(&mut h, tm::WHITEGATE_SCENE);
    h
}

/// Stand at `at`, talk, close.
fn talk_at(h: &mut Authority, at: Vec3) -> bool {
    h.state.player.position = at;
    let opened = send(h, Command::Interact);
    send(h, Command::CloseDialogue);
    opened
}
/// Talk to `actor`, the speaker it is in its scene.
fn talk_to(h: &mut Authority, scene: u64, actor: u32) {
    place(h, scene);
    let i = speakers(scene)
        .iter()
        .position(|(id, ..)| *id == actor)
        .unwrap();
    assert!(talk_at(h, SPOTS[i].1));
}

fn pages(h: &Authority, id: u32) -> Vec<String> {
    h.state
        .npcs
        .iter()
        .find(|n| n.id == id)
        .unwrap()
        .pages
        .clone()
}
fn mission_logs(h: &Authority) -> Vec<u8> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::AhtUrhganMission(step) => Some(step),
            _ => None,
        })
        .collect()
}
fn field_logs(h: &Authority) -> Vec<(u8, Event)> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::AhtUrhganBattlefield { index, event } => Some((index, event)),
            _ => None,
        })
        .collect()
}

/// A cold restore of `cp` standing in `scene` with the r7 (or r6) shape.
fn cold(cp: &Checkpoint, scene: u64, chapter_four: bool) -> Result<Authority, String> {
    let mut h = fixture(chapter_four);
    place(&mut h, scene);
    h.restore(cp.clone())?;
    Ok(h)
}

/// Examine the battlefield device of `scene` (the Headstone, the Cutter or
/// the Decorative Bronze Gate).
fn device(h: &mut Authority, scene: u64) -> bool {
    if h.state.area.as_ref().unwrap().binding().scene != scene {
        place(h, scene);
    }
    let i = speakers(scene).len() - 1;
    talk_at(h, SPOTS[i].1)
}

/// Missions 1 to 21 unseeded, Jazaraat and the crew fought: the line waits
/// at Shield of Diplomacy.
fn to_shield(h: &mut Authority) {
    for step in 0..ml::UNDERSEA_SCOUTING {
        let s = tm::stage(step).unwrap();
        talk_to(h, s.scene, s.actor);
        assert_eq!(h.state.aht.completed(), step + 1, "{}", s.prompt);
    }
    talk_to(h, tm::ALZADAAL_SCENE, tm::UNDERSEA_SPEAKER);
    talk_to(h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    talk_to(h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::ROYAL_PUPPETEER);
    place(h, tm::AYDEEWA_SCENE);
    fight(h, ameretat().id);
    talk_to(h, tm::NASHMAU_SCENE, tm::PYOPYOROON);
    assert!(device(h, tm::CAEDARVA_SCENE));
    fight(h, JAZARAAT);
    talk_to(h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::THE_BLACK_COFFIN);
    assert!(device(h, tm::ARRAPAGO_SCENE));
    fight(h, CREW);
    assert_eq!(h.state.aht.completed(), ml::GHOSTS_OF_THE_PAST);
    for (scene, actor) in [
        (tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM),
        (tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE),
        (tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM),
        (tm::WHITEGATE_SCENE, tm::RAILLEFAL),
        (tm::AYDEEWA_SCENE, tm::BLANK_TARGET),
        (tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM),
    ] {
        let before = h.state.aht.completed();
        talk_to(h, scene, actor);
        assert_eq!(h.state.aht.completed(), before + 1, "{actor:#010x}");
    }
    assert_eq!(h.state.aht.completed(), ml::SHIELD_OF_DIPLOMACY);
}

/// Missions 23 to 28 after the win: Naja three times, the Imperial
/// Whitegate, the blank target in Aydeewa, the Door: Walahra Temple.
const AFTER_SHIELD: [(u64, u32); 6] = [
    (tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM),
    (tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM),
    (tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM),
    (tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE),
    (tm::AYDEEWA_SCENE, tm::BLANK_TARGET),
    (tm::WHITEGATE_SCENE, tm::WALAHRA_DOOR),
];

#[test]
fn aht_urhgan_walk_from_mission_one_to_puppet_in_peril_with_shield_of_diplomacy_real() {
    let mut h = fixture(true);
    to_shield(&mut h);
    // Naja points to Navukgo instead of the 28E wait.
    place(&mut h, tm::WHITEGATE_SCENE);
    let naja = pages(&h, tm::NAJA_SALAHEEM);
    assert_eq!(naja.last().unwrap(), tm::SHIELD_HINT);
    assert!(!naja.iter().any(|l| l == tm::SHIELD_NOTE));
    // Khimaira is hidden until the gate opens the battlefield.
    place(&mut h, tm::NAVUKGO_SCENE);
    assert!(!h.state.npc_visible(KHIMAIRA));
    assert!(pages(&h, ch4::BRONZE_GATE.id)[0].contains("Examine the gate again"));
    // A mid-mission save Continues cold exactly, twice.
    let mid = h.checkpoint();
    let first = cold(&mid, tm::NAVUKGO_SCENE, true).unwrap();
    assert_eq!(first.checkpoint(), mid);
    assert_eq!(
        cold(&first.checkpoint(), tm::NAVUKGO_SCENE, true)
            .unwrap()
            .checkpoint(),
        mid
    );
    // The gate opens the fight; a second examine opens nothing more.
    assert!(device(&mut h, tm::NAVUKGO_SCENE));
    assert_eq!(h.state.aht_battlefields.active_index(), Some(2));
    assert!(h.state.npc_visible(KHIMAIRA));
    assert_eq!(field_logs(&h).last(), Some(&(2, Event::Entered)));
    assert!(pages(&h, ch4::BRONZE_GATE.id)[0].contains("Defeat Khimaira 13"));
    let entered = field_logs(&h).len();
    assert!(device(&mut h, tm::NAVUKGO_SCENE));
    assert_eq!(field_logs(&h).len(), entered);
    // The open fight Continues cold exactly (BCF4, open index 2).
    let open = h.checkpoint();
    let bytes = open.aht_battlefields.encode().unwrap();
    assert_eq!(&bytes[..8], b"FFXIBCF4");
    assert_eq!(bytes[8], 3, "open index 2");
    let resumed = cold(&open, tm::NAVUKGO_SCENE, true).unwrap();
    assert_eq!(resumed.checkpoint(), open);
    assert!(resumed.state.npc_visible(KHIMAIRA));
    // The win completes Shield of Diplomacy in the same commit.
    fight(&mut h, KHIMAIRA);
    assert_eq!(h.state.aht.completed(), ml::SOCIAL_GRACES);
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!((0..3).all(|i| h.state.aht_battlefields.won(i)));
    assert_eq!(field_logs(&h).last(), Some(&(2, Event::Won)));
    assert_eq!(mission_logs(&h).last(), Some(&ml::SHIELD_OF_DIPLOMACY));
    let line = h
        .state
        .battle
        .entries()
        .iter()
        .rev()
        .find(|e| !e.kind.is_award())
        .unwrap()
        .kind
        .line();
    assert!(
        line.contains("Shield of Diplomacy complete") && line.contains(tm::SHIELD_LOG),
        "{line}"
    );
    assert!(!h.state.npc_visible(KHIMAIRA));
    assert!(device(&mut h, tm::NAVUKGO_SCENE));
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(pages(&h, ch4::BRONZE_GATE.id)[0].contains("empty chamber"));
    // 23 to 28.
    for (scene, actor) in AFTER_SHIELD {
        let before = h.state.aht.completed();
        talk_to(&mut h, scene, actor);
        assert_eq!(h.state.aht.completed(), before + 1, "{actor:#010x}");
    }
    assert_eq!(h.state.aht.completed(), ml::PUPPET_IN_PERIL);
    assert!(tm::waiting(h.state.aht, tm::Shape::ChapterFour));
    assert_eq!(pages(&h, tm::WALAHRA_DOOR).last().unwrap(), tm::PUPPET_NOTE);
    // The stop holds: every Whitegate speaker repeats itself.
    for spot in &SPOTS[..speakers(tm::WHITEGATE_SCENE).len()] {
        assert!(talk_at(&mut h, spot.1));
    }
    assert_eq!(h.state.aht.completed(), ml::PUPPET_IN_PERIL);
    assert!(
        tm::status(h.state.aht, tm::Shape::ChapterFour).contains("Puppet in Peril (unavailable)")
    );
    // The bounded battle log keeps a contiguous run of completions ending
    // at Bastion of Knowledge, past Shield of Diplomacy's.
    let logs = mission_logs(&h);
    let first = ml::PUPPET_IN_PERIL - logs.len() as u8;
    assert!(first <= ml::SHIELD_OF_DIPLOMACY);
    assert_eq!(logs, (first..ml::PUPPET_IN_PERIL).collect::<Vec<_>>());
    // Exactly the replayed key items; other lines untouched.
    assert_eq!(
        h.state.key_items.aht_urhgan_only(),
        tm::expected_keys(ml::PUPPET_IN_PERIL).unwrap()
    );
    assert_eq!(h.state.cop, Default::default());
    assert_eq!(h.state.zilart, Default::default());
    // The stop Continues cold exactly; the r6 shape refuses it unchanged.
    let stop = h.checkpoint();
    assert_eq!(
        cold(&stop, tm::WHITEGATE_SCENE, true).unwrap().checkpoint(),
        stop
    );
    let mut r6 = fixture(false);
    let untouched = r6.checkpoint();
    assert!(r6
        .restore(stop)
        .err()
        .unwrap()
        .contains("beyond Shield of Diplomacy"));
    assert_eq!(r6.checkpoint(), untouched);
}

#[test]
fn shield_of_diplomacy_lost_by_knockout_and_by_time_then_won() {
    let mut h = fixture(true);
    to_shield(&mut h);
    // Knocked out: the battlefield is lost, Khimaira hides again.
    assert!(device(&mut h, tm::NAVUKGO_SCENE));
    engage(&mut h, KHIMAIRA);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(!h.state.aht_battlefields.won(2));
    assert_eq!(field_logs(&h).last(), Some(&(2, Event::Fell)));
    assert!(!h.state.npc_visible(KHIMAIRA));
    assert_eq!(h.state.aht.completed(), ml::SHIELD_OF_DIPLOMACY);
    rested(&mut h);
    // Out of time: the narrow (BCF4) record with one tick left.
    assert!(device(&mut h, tm::NAVUKGO_SCENE));
    let mut cp = h.checkpoint();
    let mut bytes = cp.aht_battlefields.encode().unwrap();
    assert_eq!(&bytes[..8], b"FFXIBCF4");
    assert_eq!(bytes[8], 3, "open index 2");
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.aht_battlefields = Ledger::<AhtUrhgan>::decode(&bytes).unwrap();
    h.restore(cp).unwrap();
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert_eq!(field_logs(&h).last(), Some(&(2, Event::TimedOut)));
    let line = h
        .state
        .battle
        .entries()
        .iter()
        .rev()
        .find(|e| !e.kind.is_award())
        .unwrap()
        .kind
        .line();
    assert!(
        line.contains("examine the Decorative Bronze Gate"),
        "{line}"
    );
    assert!(!h.state.npc_visible(KHIMAIRA));
    assert_eq!(h.state.aht.completed(), ml::SHIELD_OF_DIPLOMACY);
    // A lost record Continues cold exactly; then the third try wins.
    let lost = h.checkpoint();
    assert_eq!(
        cold(&lost, tm::NAVUKGO_SCENE, true).unwrap().checkpoint(),
        lost
    );
    assert!(device(&mut h, tm::NAVUKGO_SCENE));
    fight(&mut h, KHIMAIRA);
    assert_eq!(h.state.aht.completed(), ml::SOCIAL_GRACES);
    assert!(h.state.aht_battlefields.won(2));
}

#[test]
fn chapter_four_steps_cannot_be_taken_out_of_order() {
    // Before Shield of Diplomacy is due, the gate opens nothing and the
    // Walahra Temple door does nothing.
    let mut h = fixture(true);
    for step in 0..ml::UNDERSEA_SCOUTING {
        let s = tm::stage(step).unwrap();
        talk_to(&mut h, s.scene, s.actor);
    }
    assert!(device(&mut h, tm::NAVUKGO_SCENE));
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(!h.state.npc_visible(KHIMAIRA));
    assert!(pages(&h, ch4::BRONZE_GATE.id)[0].contains("shut fast"));
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::WALAHRA_DOOR);
    assert_eq!(h.state.aht.completed(), ml::UNDERSEA_SCOUTING);
    // At Shield of Diplomacy: Naja, the Imperial Whitegate, the target and
    // the door complete nothing; Khimaira cannot be engaged before the gate
    // opens the fight.
    let mut h = fixture(true);
    to_shield(&mut h);
    for (scene, actor) in [
        (tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM),
        (tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE),
        (tm::WHITEGATE_SCENE, tm::WALAHRA_DOOR),
        (tm::AYDEEWA_SCENE, tm::BLANK_TARGET),
    ] {
        talk_to(&mut h, scene, actor);
    }
    assert_eq!(h.state.aht.completed(), ml::SHIELD_OF_DIPLOMACY);
    place(&mut h, tm::NAVUKGO_SCENE);
    h.state.player.position = Vec3::new(0., 0., 8.8);
    assert!(!h.state.npc_visible(KHIMAIRA));
    send(&mut h, Command::SelectTarget(Some(KHIMAIRA)));
    send(&mut h, Command::Engage);
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    // After the win: the Imperial Whitegate before Seal of the Serpent, the
    // target before Misplaced Nobility and the door before Bastion of
    // Knowledge do nothing; the gate cannot repeat.
    assert!(device(&mut h, tm::NAVUKGO_SCENE));
    fight(&mut h, KHIMAIRA);
    for (scene, actor) in [
        (tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE),
        (tm::AYDEEWA_SCENE, tm::BLANK_TARGET),
        (tm::WHITEGATE_SCENE, tm::WALAHRA_DOOR),
    ] {
        talk_to(&mut h, scene, actor);
    }
    assert!(device(&mut h, tm::NAVUKGO_SCENE));
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert_eq!(h.state.aht.completed(), ml::SOCIAL_GRACES);
    for _ in 0..3 {
        talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    }
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::WALAHRA_DOOR);
    talk_to(&mut h, tm::AYDEEWA_SCENE, tm::BLANK_TARGET);
    assert_eq!(h.state.aht.completed(), ml::SEAL_OF_THE_SERPENT);
}

#[test]
fn chapter_four_needs_its_capability_and_refuses_its_records_elsewhere() {
    // The r6 shape: the line stops at Shield of Diplomacy; the gate and the
    // Walahra Temple door are silent bystanders.
    let mut r6 = fixture(false);
    to_shield(&mut r6);
    assert!(device(&mut r6, tm::NAVUKGO_SCENE));
    assert_eq!(r6.state.aht_battlefields.active(), None);
    assert_eq!(pages(&r6, ch4::BRONZE_GATE.id), vec!["Hello."]);
    talk_to(&mut r6, tm::WHITEGATE_SCENE, tm::WALAHRA_DOOR);
    assert_eq!(pages(&r6, tm::WALAHRA_DOOR), vec!["Hello."]);
    assert_eq!(r6.state.aht.completed(), ml::SHIELD_OF_DIPLOMACY);
    assert_eq!(
        pages(&r6, tm::NAJA_SALAHEEM).last().unwrap(),
        tm::SHIELD_NOTE
    );
    let r6_stop = r6.checkpoint();
    // An r6 stop save Continues exactly in the r7 shape.
    assert_eq!(
        cold(&r6_stop, tm::WHITEGATE_SCENE, true)
            .unwrap()
            .checkpoint(),
        r6_stop
    );
    // The builder needs the 28E capability and is pre-creation only.
    let mut bare = bard_actions::tests::hostile_fixture(75, true, true, true);
    bare.state.toau_available = true;
    bare.state.toau_missions = true;
    bare.state.toau_chapter_one = true;
    bare.state.toau_chapter_two = true;
    assert!(bare.with_toau_chapter_four(true).is_err());
    // An r7 open Khimaira fight and an r7 save past the r6 stop are refused
    // unchanged by r6, r5, r3 and without the policy.
    let mut h = fixture(true);
    to_shield(&mut h);
    assert!(device(&mut h, tm::NAVUKGO_SCENE));
    let open = h.checkpoint();
    fight(&mut h, KHIMAIRA);
    let past = h.checkpoint();
    assert_eq!(past.aht.completed(), ml::SOCIAL_GRACES);
    for cp in [open.clone(), past.clone()] {
        for (toau, missions, one, two, three) in [
            (true, true, true, true, true),
            (true, true, true, true, false),
            (true, true, true, false, false),
            (true, false, false, false, false),
            (false, false, false, false, false),
        ] {
            let mut refuse = fixture(false);
            refuse.state.toau_available = toau;
            refuse.state.toau_missions = missions;
            refuse.state.toau_chapter_one = one;
            refuse.state.toau_chapter_two = two;
            refuse.state.toau_chapter_three = three;
            place(&mut refuse, tm::NAVUKGO_SCENE);
            let untouched = refuse.checkpoint();
            assert!(refuse.restore(cp.clone()).is_err(), "{toau} {three}");
            assert_eq!(refuse.checkpoint(), untouched);
        }
    }
    // Both Continue cold exactly in the r7 shape.
    for cp in [open.clone(), past] {
        assert_eq!(cold(&cp, tm::NAVUKGO_SCENE, true).unwrap().checkpoint(), cp);
    }
    // A Shield of Diplomacy win with the step still due, and (tampering)
    // progress beyond the r7 stop.
    let mut won_open = open.clone();
    let mut l = Ledger::<AhtUrhgan>::default();
    for i in [0, 1, 2] {
        assert!(l.enter(i));
        l.resolve(crate::battlefield::Outcome::Won);
    }
    won_open.aht_battlefields = l;
    // The step in progress may hold its win: the mission may ask for more
    // after its fight (`crate::story_beats`).
    assert!(cold(&won_open, tm::NAVUKGO_SCENE, true).is_ok());
    // 28G: the line now runs on past Puppet in Peril, through its three
    // later fights.
    let mut beyond = open;
    let mut all = Ledger::<AhtUrhgan>::default();
    for i in 0..crate::battlefield::AHT_URHGAN.len() {
        assert!(all.enter(i));
        all.resolve(crate::battlefield::Outcome::Won);
    }
    beyond.aht_battlefields = all;
    while !beyond.aht.finished() {
        let (mut p, mut k) = (beyond.aht, beyond.key_items);
        assert!(p.complete(&mut k, &beyond.aht_battlefields).unwrap());
        (beyond.aht, beyond.key_items) = (p, k);
    }
    assert!(beyond.aht.finished());
    assert!(cold(&beyond, tm::WHITEGATE_SCENE, true)
        .err()
        .unwrap()
        .contains("beyond Puppet in Peril"));
}
