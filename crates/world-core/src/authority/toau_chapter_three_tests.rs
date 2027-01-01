//! Treasures of Aht Urhgan 28E (the `toau-working-r6` shape) through the
//! ordinary Interact and combat commands with no seeded completion: the
//! line from mission 1 to the Shield of Diplomacy stop, with 13 Lost
//! Kingdom's Jazaraat and 15 The Black Coffin's crew fought (the latter won,
//! lost by knockout and by time). Also wrong order, the r5 shape, earlier
//! shapes and policy-off refusals, tampered records and cold Continues
//! (mid-fight included).
//!
//! Analytical fixtures on the 28D pattern: each scene's speakers stand at
//! +2 X, -2 X and -4 Z, a battlefield device (Jazaraat's Headstone, the
//! Cutter) at +2 X with its opponent at +10 Z, and a Great Ameretat at +10 Z
//! in Aydeewa. The capabilities are set on the created state; the walks are
//! exercised by `walk_route` on the staged bundles and by the stage baker.
use super::cop_chapter_five_tests::{engage, fight, rested};
use super::*;
use crate::battlefield::{Event, Ledger};
use crate::key_items::KeyItem;
use crate::mission_line::{self as ml, AhtUrhgan};
use crate::toau_chapter_three as ch3;
use crate::toau_chapter_two as ch2;
use crate::toau_missions as tm;

const JAZARAAT: u32 = ch2::JAZARAAT_FOES[0].id;
const CREW: u32 = ch3::BLACK_COFFIN_FOES[0].id;
/// Where each speaker of a scene stands, and where the player stands to
/// talk to it.
const SPOTS: [(Vec3, Vec3); 3] = [
    (Vec3::new(2., 0., 0.), Vec3::new(1., 0., 0.)),
    (Vec3::new(-2., 0., 0.), Vec3::new(-1., 0., 0.)),
    (Vec3::new(0., 0., -4.), Vec3::new(0., 0., -3.)),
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
                    .find(|a| a.id == id)
                    .map(|a| (a.row, a.name))
            })
            .unwrap()
    };
    // The 28F speaker (the Walahra Temple door) is not staged in this shape,
    // nor are the 28G stages (the Cutter's).
    for s in tm::STAGES.iter().filter(|s| {
        s.scene == scene
            && s.step < ml::PUPPET_IN_PERIL
            && !crate::toau_chapter_four::SESSION_SPEAKERS
                .iter()
                .any(|a| a.id == s.actor)
    }) {
        if out.iter().all(|(id, ..)| *id != s.actor) {
            let (row, name) = named(s.actor);
            out.push((s.actor, row, name));
        }
    }
    if scene == tm::CAEDARVA_SCENE {
        out.push((ch2::HEADSTONE.id, ch2::HEADSTONE.row, ch2::HEADSTONE.name));
    }
    if scene == tm::ARRAPAGO_SCENE {
        out.push((ch3::CUTTER.id, ch3::CUTTER.row, ch3::CUTTER.name));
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

/// The 28E shape (`chapter_three`), or the 28D (`toau-working-r5`) shape.
fn fixture(chapter_three: bool) -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.toau_available = true;
    h.state.toau_missions = true;
    h.state.toau_chapter_one = true;
    h.state.toau_chapter_two = true;
    h.state.toau_chapter_three = chapter_three;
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

/// A cold restore of `cp` standing in `scene` with the r6 (or r5) shape.
fn cold(cp: &Checkpoint, scene: u64, chapter_three: bool) -> Result<Authority, String> {
    let mut h = fixture(chapter_three);
    place(&mut h, scene);
    h.restore(cp.clone())?;
    Ok(h)
}

/// Examine the battlefield device of `scene` (the Headstone or the Cutter).
fn device(h: &mut Authority, scene: u64) -> bool {
    if h.state.area.as_ref().unwrap().binding().scene != scene {
        place(h, scene);
    }
    let i = speakers(scene).len() - 1;
    talk_at(h, SPOTS[i].1)
}

/// Missions 1 to 14 unseeded, Jazaraat fought: the line waits at The Black
/// Coffin with the coin.
fn to_black_coffin(h: &mut Authority) {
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
    assert!(h.state.key_items.has(KeyItem::JodysAcid));
    talk_to(h, tm::NASHMAU_SCENE, tm::PYOPYOROON);
    assert_eq!(h.state.aht.completed(), ml::LOST_KINGDOM);
    assert!(device(h, tm::CAEDARVA_SCENE));
    assert_eq!(h.state.aht_battlefields.active_index(), Some(0));
    fight(h, JAZARAAT);
    assert_eq!(h.state.aht.completed(), ml::THE_DOLPHIN_CREST);
    talk_to(h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::THE_BLACK_COFFIN);
    assert!(h.state.key_items.has(KeyItem::EphramadianGoldCoin));
}

#[test]
fn aht_urhgan_walk_from_mission_one_to_shield_of_diplomacy_with_the_black_coffin_real() {
    let mut h = fixture(true);
    to_black_coffin(&mut h);
    // Naja points to the Cutter instead of the 28D wait.
    place(&mut h, tm::WHITEGATE_SCENE);
    let naja = pages(&h, tm::NAJA_SALAHEEM);
    assert_eq!(naja.last().unwrap(), tm::BLACK_COFFIN_HINT);
    assert!(!naja.iter().any(|l| l == tm::BLACK_COFFIN_NOTE));
    // The crew is hidden until the Cutter opens the battlefield.
    place(&mut h, tm::ARRAPAGO_SCENE);
    assert!(!h.state.npc_visible(CREW));
    assert!(pages(&h, ch3::CUTTER.id)[0].contains("Examine the Cutter again"));
    // A mid-mission save Continues cold exactly, twice.
    let mid = h.checkpoint();
    let first = cold(&mid, tm::ARRAPAGO_SCENE, true).unwrap();
    assert_eq!(first.checkpoint(), mid);
    assert_eq!(
        cold(&first.checkpoint(), tm::ARRAPAGO_SCENE, true)
            .unwrap()
            .checkpoint(),
        mid
    );
    // The Cutter opens the fight; a second examine opens nothing more.
    assert!(device(&mut h, tm::ARRAPAGO_SCENE));
    assert_eq!(h.state.aht_battlefields.active_index(), Some(1));
    assert!(h.state.npc_visible(CREW));
    assert_eq!(field_logs(&h).last(), Some(&(1, Event::Entered)));
    assert!(pages(&h, ch3::CUTTER.id)[0].contains("Defeat the crew"));
    let entered = field_logs(&h).len();
    assert!(device(&mut h, tm::ARRAPAGO_SCENE));
    assert_eq!(field_logs(&h).len(), entered);
    // The open fight Continues cold exactly (BCF4, open index 1).
    let open = h.checkpoint();
    let bytes = open.aht_battlefields.encode().unwrap();
    assert_eq!(&bytes[..8], b"FFXIBCF4");
    assert_eq!(bytes[8], 2, "open index 1");
    let resumed = cold(&open, tm::ARRAPAGO_SCENE, true).unwrap();
    assert_eq!(resumed.checkpoint(), open);
    assert!(resumed.state.npc_visible(CREW));
    // The win completes The Black Coffin in the same commit.
    fight(&mut h, CREW);
    assert_eq!(h.state.aht.completed(), ml::GHOSTS_OF_THE_PAST);
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(h.state.aht_battlefields.won(0) && h.state.aht_battlefields.won(1));
    assert!(h.state.key_items.has(KeyItem::EphramadianGoldCoin));
    assert_eq!(field_logs(&h).last(), Some(&(1, Event::Won)));
    assert_eq!(mission_logs(&h).last(), Some(&ml::THE_BLACK_COFFIN));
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
        line.contains("The Black Coffin complete") && line.contains(tm::BLACK_COFFIN_LOG),
        "{line}"
    );
    assert!(!h.state.npc_visible(CREW));
    assert!(device(&mut h, tm::ARRAPAGO_SCENE));
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(pages(&h, ch3::CUTTER.id)[0].contains("mooring"));
    // 16 to 21: Naja, the Imperial Whitegate, Naja, Raillefal at the
    // teahouse, the blank target in Aydeewa, Naja.
    for (scene, actor) in [
        (tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM),
        (tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE),
        (tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM),
        (tm::WHITEGATE_SCENE, tm::RAILLEFAL),
        (tm::AYDEEWA_SCENE, tm::BLANK_TARGET),
        (tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM),
    ] {
        let before = h.state.aht.completed();
        talk_to(&mut h, scene, actor);
        assert_eq!(h.state.aht.completed(), before + 1, "{actor:#010x}");
    }
    assert_eq!(h.state.aht.completed(), ml::SHIELD_OF_DIPLOMACY);
    assert!(tm::waiting(h.state.aht, tm::Shape::ChapterThree));
    assert_eq!(
        pages(&h, tm::NAJA_SALAHEEM).last().unwrap(),
        tm::SHIELD_NOTE
    );
    // The stop holds: every Whitegate speaker repeats itself.
    for spot in SPOTS {
        assert!(talk_at(&mut h, spot.1));
    }
    assert_eq!(h.state.aht.completed(), ml::SHIELD_OF_DIPLOMACY);
    assert!(tm::status(h.state.aht, tm::Shape::ChapterThree)
        .contains("Shield of Diplomacy (unavailable)"));
    // Gate B1: the feed is bounded and the line's fights now take more
    // swings (creature hide), so the earliest mission entries may have
    // scrolled out; what remains is the exact, ordered tail of the line.
    let logs = mission_logs(&h);
    assert!(!logs.is_empty());
    assert_eq!(
        logs,
        (ml::SHIELD_OF_DIPLOMACY - logs.len() as u8..ml::SHIELD_OF_DIPLOMACY).collect::<Vec<_>>()
    );
    // Exactly the replayed key items; other lines untouched.
    assert_eq!(
        h.state.key_items.aht_urhgan_only(),
        tm::expected_keys(ml::SHIELD_OF_DIPLOMACY).unwrap()
    );
    assert_eq!(h.state.cop, Default::default());
    assert_eq!(h.state.zilart, Default::default());
    // The stop Continues cold exactly; the r5 shape refuses it unchanged.
    let stop = h.checkpoint();
    assert_eq!(
        cold(&stop, tm::WHITEGATE_SCENE, true).unwrap().checkpoint(),
        stop
    );
    let mut r5 = fixture(false);
    let untouched = r5.checkpoint();
    assert!(r5
        .restore(stop)
        .err()
        .unwrap()
        .contains("beyond The Black Coffin"));
    assert_eq!(r5.checkpoint(), untouched);
}

#[test]
fn the_black_coffin_lost_by_knockout_and_by_time_then_won() {
    let mut h = fixture(true);
    to_black_coffin(&mut h);
    // Knocked out: the battlefield is lost, the crew hides again.
    assert!(device(&mut h, tm::ARRAPAGO_SCENE));
    engage(&mut h, CREW);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(!h.state.aht_battlefields.won(1));
    assert_eq!(field_logs(&h).last(), Some(&(1, Event::Fell)));
    assert!(!h.state.npc_visible(CREW));
    assert_eq!(h.state.aht.completed(), ml::THE_BLACK_COFFIN);
    rested(&mut h);
    // Out of time: the narrow (BCF4) record with one tick left.
    assert!(device(&mut h, tm::ARRAPAGO_SCENE));
    let mut cp = h.checkpoint();
    let mut bytes = cp.aht_battlefields.encode().unwrap();
    assert_eq!(&bytes[..8], b"FFXIBCF4");
    assert_eq!(bytes[8], 2, "open index 1");
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.aht_battlefields = Ledger::<AhtUrhgan>::decode(&bytes).unwrap();
    h.restore(cp).unwrap();
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert_eq!(field_logs(&h).last(), Some(&(1, Event::TimedOut)));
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
    assert!(line.contains("examine the Cutter"), "{line}");
    assert!(!h.state.npc_visible(CREW));
    assert_eq!(h.state.aht.completed(), ml::THE_BLACK_COFFIN);
    // A lost record Continues cold exactly; then the third try wins.
    let lost = h.checkpoint();
    assert_eq!(
        cold(&lost, tm::ARRAPAGO_SCENE, true).unwrap().checkpoint(),
        lost
    );
    assert!(device(&mut h, tm::ARRAPAGO_SCENE));
    fight(&mut h, CREW);
    assert_eq!(h.state.aht.completed(), ml::GHOSTS_OF_THE_PAST);
    assert!(h.state.aht_battlefields.won(1));
}

#[test]
fn chapter_three_steps_cannot_be_taken_out_of_order() {
    let mut h = fixture(true);
    // Before Lost Kingdom is won, the Cutter opens nothing and the 28E
    // speakers do nothing.
    for step in 0..ml::UNDERSEA_SCOUTING {
        let s = tm::stage(step).unwrap();
        talk_to(&mut h, s.scene, s.actor);
    }
    assert!(device(&mut h, tm::ARRAPAGO_SCENE));
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(!h.state.npc_visible(CREW));
    assert!(pages(&h, ch3::CUTTER.id)[0].contains("moored"));
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE);
    talk_to(&mut h, tm::AYDEEWA_SCENE, tm::BLANK_TARGET);
    assert_eq!(h.state.aht.completed(), ml::UNDERSEA_SCOUTING);
    // At The Black Coffin: talking to Naja, the gate, Raillefal or the
    // target completes nothing; the crew cannot be engaged before the Cutter
    // opens the fight.
    let mut h = fixture(true);
    to_black_coffin(&mut h);
    for (scene, actor) in [
        (tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM),
        (tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE),
        (tm::WHITEGATE_SCENE, tm::RAILLEFAL),
        (tm::AYDEEWA_SCENE, tm::BLANK_TARGET),
    ] {
        talk_to(&mut h, scene, actor);
    }
    assert_eq!(h.state.aht.completed(), ml::THE_BLACK_COFFIN);
    place(&mut h, tm::ARRAPAGO_SCENE);
    h.state.player.position = Vec3::new(0., 0., 8.8);
    assert!(!h.state.npc_visible(CREW));
    send(&mut h, Command::SelectTarget(Some(CREW)));
    send(&mut h, Command::Engage);
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    // A Black Coffin save without the coin (tampered) is refused, and the
    // Cutter would not open for it.
    let mut bare = h.checkpoint();
    assert!(bare.key_items.take(KeyItem::EphramadianGoldCoin));
    assert!(cold(&bare, tm::ARRAPAGO_SCENE, true)
        .err()
        .unwrap()
        .contains("disagree"));
    // After the win: the blank target before Sweets for the Soul, and
    // Raillefal before Passing Glory, do nothing; the gate cannot repeat.
    assert!(device(&mut h, tm::ARRAPAGO_SCENE));
    fight(&mut h, CREW);
    talk_to(&mut h, tm::AYDEEWA_SCENE, tm::BLANK_TARGET);
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::RAILLEFAL);
    assert_eq!(h.state.aht.completed(), ml::GHOSTS_OF_THE_PAST);
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE);
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE);
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::RAILLEFAL);
    talk_to(&mut h, tm::AYDEEWA_SCENE, tm::BLANK_TARGET);
    assert_eq!(h.state.aht.completed(), ml::PASSING_GLORY);
}

#[test]
fn chapter_three_needs_its_capability_and_refuses_its_records_elsewhere() {
    // The r5 shape: the line stops at The Black Coffin; the Cutter, the
    // gate and the target are silent bystanders.
    let mut r5 = fixture(false);
    to_black_coffin(&mut r5);
    assert!(device(&mut r5, tm::ARRAPAGO_SCENE));
    assert_eq!(r5.state.aht_battlefields.active(), None);
    assert_eq!(pages(&r5, ch3::CUTTER.id), vec!["Hello."]);
    talk_to(&mut r5, tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE);
    assert_eq!(pages(&r5, tm::IMPERIAL_WHITEGATE), vec!["Hello."]);
    assert_eq!(r5.state.aht.completed(), ml::THE_BLACK_COFFIN);
    assert_eq!(
        pages(&r5, tm::NAJA_SALAHEEM).last().unwrap(),
        tm::BLACK_COFFIN_NOTE
    );
    let r5_stop = r5.checkpoint();
    // An r5 stop save Continues exactly in the r6 shape.
    assert_eq!(
        cold(&r5_stop, tm::WHITEGATE_SCENE, true)
            .unwrap()
            .checkpoint(),
        r5_stop
    );
    // The builder needs the 28D capability and is pre-creation only.
    let mut bare = bard_actions::tests::hostile_fixture(75, true, true, true);
    bare.state.toau_available = true;
    bare.state.toau_missions = true;
    bare.state.toau_chapter_one = true;
    assert!(bare.with_toau_chapter_three(true).is_err());
    // An r6 open crew fight and an r6 save past the r5 stop are refused
    // unchanged by r5, by r3 and without the policy.
    let mut h = fixture(true);
    to_black_coffin(&mut h);
    assert!(device(&mut h, tm::ARRAPAGO_SCENE));
    let open = h.checkpoint();
    fight(&mut h, CREW);
    let past = h.checkpoint();
    assert_eq!(past.aht.completed(), ml::GHOSTS_OF_THE_PAST);
    for cp in [open.clone(), past.clone()] {
        for (toau, missions, one, two) in [
            (true, true, true, true),
            (true, true, true, false),
            (true, false, false, false),
            (false, false, false, false),
        ] {
            let mut refuse = fixture(false);
            refuse.state.toau_available = toau;
            refuse.state.toau_missions = missions;
            refuse.state.toau_chapter_one = one;
            refuse.state.toau_chapter_two = two;
            place(&mut refuse, tm::ARRAPAGO_SCENE);
            let untouched = refuse.checkpoint();
            assert!(refuse.restore(cp.clone()).is_err(), "{toau} {two}");
            assert_eq!(refuse.checkpoint(), untouched);
        }
    }
    // Both Continue cold exactly in the r6 shape.
    for cp in [open.clone(), past] {
        assert_eq!(
            cold(&cp, tm::ARRAPAGO_SCENE, true).unwrap().checkpoint(),
            cp
        );
    }
    // A Black Coffin win with the step still due, and (tampering) progress
    // beyond the r6 stop.
    let mut won_open = open.clone();
    let mut l = Ledger::<AhtUrhgan>::default();
    for i in [0, 1] {
        assert!(l.enter(i));
        l.resolve(crate::battlefield::Outcome::Won);
    }
    won_open.aht_battlefields = l;
    // The step in progress may hold its win: the mission may ask for more
    // after its fight (`crate::story_beats`).
    assert!(cold(&won_open, tm::ARRAPAGO_SCENE, true).is_ok());
    // 28F: the line runs on past Shield of Diplomacy (its fight, index 2,
    // won in the tampered ledger).
    let mut beyond = open;
    assert!(l.enter(2));
    l.resolve(crate::battlefield::Outcome::Won);
    beyond.aht_battlefields = l;
    while beyond.aht.completed() <= ml::SHIELD_OF_DIPLOMACY {
        let (mut p, mut k) = (beyond.aht, beyond.key_items);
        assert!(p.complete(&mut k, &beyond.aht_battlefields).unwrap());
        (beyond.aht, beyond.key_items) = (p, k);
    }
    assert_eq!(beyond.aht.completed(), ml::SOCIAL_GRACES);
    assert!(cold(&beyond, tm::WHITEGATE_SCENE, true)
        .err()
        .unwrap()
        .contains("beyond Shield of Diplomacy"));
}
