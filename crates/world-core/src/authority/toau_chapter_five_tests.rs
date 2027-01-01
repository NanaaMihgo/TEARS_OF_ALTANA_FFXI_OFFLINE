//! Treasures of Aht Urhgan 28G (the `toau-working-r8` shape) through the
//! ordinary Interact and combat commands with no seeded completion: the
//! line from mission 1 to the Stirrings of War stop, with every fight of the
//! line fought (Jazaraat, the crew, Khimaira 13, Lancelord Gaheel Ja, the
//! K23H1-LAMIA and Gessho with his clones). Each 28G fight is won and lost
//! (by knockout and by time). Also wrong order, the Periqia stand-in
//! devices, the r7 shape, earlier shapes and policy-off refusals, tampered
//! records and cold Continues (mid-fight included).
//!
//! Analytical fixtures on the 28F pattern: each scene's speakers stand at
//! +2 X, -2 X, -4 Z and +4 Z (a battlefield device last, once), its
//! opponents from +10 Z, 8 m apart. The capabilities are set on the created
//! state; the walks are exercised by `walk_route` on the staged bundles and
//! by the stage baker.
use super::cop_chapter_five_tests::{engage, fight, rested};
use super::test_walks::walked;
use super::*;
use crate::battlefield::{Event, Ledger};
use crate::key_items::KeyItem;
use crate::mission_line::{self as ml, AhtUrhgan};
use crate::toau_chapter_five as ch5;
use crate::toau_chapter_four as ch4;
use crate::toau_chapter_three as ch3;
use crate::toau_chapter_two as ch2;
use crate::toau_missions as tm;

const SPOTS: [(Vec3, Vec3); 4] = [
    (Vec3::new(2., 0., 0.), Vec3::new(1., 0., 0.)),
    (Vec3::new(-2., 0., 0.), Vec3::new(-1., 0., 0.)),
    (Vec3::new(0., 0., -4.), Vec3::new(0., 0., -3.)),
    (Vec3::new(0., 0., 4.), Vec3::new(0., 0., 3.)),
];
const FOE_SPOTS: [Vec3; 4] = [
    Vec3::new(0., 0., 10.),
    Vec3::new(8., 0., 10.),
    Vec3::new(-8., 0., 10.),
    Vec3::new(0., 0., 18.),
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

/// The battlefield device of `scene`, if any.
fn device_of(scene: u64) -> Option<crate::norg::Resident> {
    [
        (tm::CAEDARVA_SCENE, ch2::HEADSTONE),
        (tm::ARRAPAGO_SCENE, ch3::CUTTER),
        (tm::NAVUKGO_SCENE, ch4::BRONZE_GATE),
        (tm::JADE_SCENE, ch5::ORNAMENTAL_DOOR),
        (tm::PERIQIA_SCENE, ch5::IRON_GATE),
        (tm::TALACCA_SCENE, ch5::ROCK_SLAB),
    ]
    .into_iter()
    .find(|(s, _)| *s == scene)
    .map(|(_, d)| d)
}
/// The opponents staged in `scene`.
fn foes_of(scene: u64) -> Vec<crate::zilart_zones::Hostile> {
    match scene {
        s if s == tm::CAEDARVA_SCENE => ch2::JAZARAAT_FOES.to_vec(),
        s if s == tm::ARRAPAGO_SCENE => ch3::BLACK_COFFIN_FOES.to_vec(),
        s if s == tm::NAVUKGO_SCENE => ch4::SHIELD_FOES.to_vec(),
        s if s == tm::JADE_SCENE => ch5::PUPPET_FOES.to_vec(),
        s if s == tm::PERIQIA_SCENE => ch5::LAMIA_FOES.to_vec(),
        s if s == tm::TALACCA_SCENE => ch5::GESSHO_FOES.to_vec(),
        s if s == tm::AYDEEWA_SCENE => vec![ameretat()],
        _ => vec![],
    }
}

/// The speakers of `scene` (each stage's actor, in step order, once), then
/// its battlefield device unless it already speaks.
fn speakers(scene: u64) -> Vec<(u32, u32, &'static str)> {
    let mut out: Vec<(u32, u32, &'static str)> = Vec::new();
    let named = |id: u32| -> (u32, &'static str) {
        crate::aht_urhgan_zones::WHITEGATE_RESIDENTS
            .iter()
            .chain(&crate::aht_urhgan_zones::BHAFLAU_RESIDENTS)
            .chain(&ch2::NASHMAU_RESIDENTS)
            .chain(&ch2::ALZADAAL_RESIDENTS)
            .chain(&ch3::ARRAPAGO_RESIDENTS)
            .chain(&ch5::TALACCA_RESIDENTS)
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
    // The 28H stages (from Stirrings of War) are not staged in this shape.
    for s in tm::STAGES
        .iter()
        .filter(|s| s.scene == scene && s.step < ml::STIRRINGS_OF_WAR)
    {
        if out.iter().all(|(id, ..)| *id != s.actor) {
            let (row, name) = named(s.actor);
            out.push((s.actor, row, name));
        }
    }
    if let Some(d) = device_of(scene) {
        if out.iter().all(|(id, ..)| *id != d.id) {
            out.push((d.id, d.row, d.name));
        }
    }
    assert!(out.len() <= SPOTS.len());
    out
}

/// Stand in `scene`: its speakers at their spots, its opponents from +10 Z,
/// and (`extra`) any further interactable (a route device).
fn place_with(h: &mut Authority, scene: u64, extra: &[(u32, u32, &str, Vec3)]) {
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
    for (f, home) in foes_of(scene).into_iter().zip(FOE_SPOTS) {
        population.push(actor(f.id, f.row, f.name, home, Role::Hostile));
    }
    for (id, row, name, home) in extra {
        population.push(actor(*id, *row, name, *home, Role::Interactable));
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
fn place(h: &mut Authority, scene: u64) {
    place_with(h, scene, &[]);
}

/// The 28G shape (`chapter_five`), or the 28F (`toau-working-r7`) shape.
pub(super) fn fixture(chapter_five: bool) -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.toau_available = true;
    h.state.toau_missions = true;
    h.state.toau_chapter_one = true;
    h.state.toau_chapter_two = true;
    h.state.toau_chapter_three = true;
    h.state.toau_chapter_four = true;
    h.state.toau_chapter_five = chapter_five;
    place(&mut h, tm::WHITEGATE_SCENE);
    h
}

fn talk_at(h: &mut Authority, at: Vec3) -> bool {
    h.state.player.position = at;
    let opened = send(h, Command::Interact);
    send(h, Command::CloseDialogue);
    opened
}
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
fn cold(cp: &Checkpoint, scene: u64, chapter_five: bool) -> Result<Authority, String> {
    let mut h = fixture(chapter_five);
    place(&mut h, scene);
    h.restore(cp.clone())?;
    Ok(h)
}
/// Examine the battlefield device of `scene`.
fn device(h: &mut Authority, scene: u64) -> bool {
    if h.state.area.as_ref().unwrap().binding().scene != scene {
        place(h, scene);
    }
    let id = device_of(scene).unwrap().id;
    let i = speakers(scene).iter().position(|(a, ..)| *a == id).unwrap();
    talk_at(h, SPOTS[i].1)
}
/// Defeat every opponent of `scene`'s open fight.
fn fight_all(h: &mut Authority, scene: u64) {
    for f in foes_of(scene) {
        fight(h, f.id);
    }
}

/// Missions 1 to 28 unseeded, every earlier fight won: the line waits at
/// Puppet in Peril (the 28F stop).
pub(super) fn to_puppet(h: &mut Authority) {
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
    fight_all(h, tm::CAEDARVA_SCENE);
    talk_to(h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::THE_BLACK_COFFIN);
    assert!(device(h, tm::ARRAPAGO_SCENE));
    fight_all(h, tm::ARRAPAGO_SCENE);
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
    assert!(device(h, tm::NAVUKGO_SCENE));
    fight_all(h, tm::NAVUKGO_SCENE);
    for (scene, actor) in [
        (tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM),
        (tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM),
        (tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM),
        (tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE),
        (tm::AYDEEWA_SCENE, tm::BLANK_TARGET),
        (tm::WHITEGATE_SCENE, tm::WALAHRA_DOOR),
    ] {
        let before = h.state.aht.completed();
        talk_to(h, scene, actor);
        assert_eq!(h.state.aht.completed(), before + 1, "{actor:#010x}");
    }
    assert_eq!(h.state.aht.completed(), ml::PUPPET_IN_PERIL);
}
type Play = dyn Fn(&mut Authority);
/// From Puppet in Peril to the step of `target` (one of the 28G fights),
/// unseeded.
pub(super) fn to_step(h: &mut Authority, target: u8) {
    to_puppet(h);
    from_puppet(h, target);
}
/// [`to_step`] from a fresh [`fixture`] (`chapter_five`), walked once per
/// test process (see `test_walks`).
fn at_step(chapter_five: bool, target: u8) -> Authority {
    walked!("at_step", (chapter_five, target), || {
        let mut h = walked!("at_puppet", chapter_five, || {
            let mut h = fixture(chapter_five);
            to_puppet(&mut h);
            h
        });
        from_puppet(&mut h, target);
        h
    })
}
fn from_puppet(h: &mut Authority, target: u8) {
    let walk: [(u8, &Play); 8] = [
        (ml::PUPPET_IN_PERIL, &|h| {
            assert!(device(h, tm::JADE_SCENE));
            fight_all(h, tm::JADE_SCENE);
        }),
        (ml::PREVALENCE_OF_PIRATES, &|h| {
            talk_to(h, tm::ARRAPAGO_SCENE, tm::CUTTER)
        }),
        (ml::SHADES_OF_VENGEANCE, &|h| {
            assert!(device(h, tm::PERIQIA_SCENE));
            fight_all(h, tm::PERIQIA_SCENE);
        }),
        (ml::IN_THE_BLOOD, &|h| {
            talk_to(h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM)
        }),
        (ml::SENTINELS_HONOR, &|h| {
            talk_to(h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM)
        }),
        (ml::TESTING_THE_WATERS, &|h| {
            talk_to(h, tm::ARRAPAGO_SCENE, tm::CUTTER)
        }),
        (ml::LEGACY_OF_THE_LOST, &|h| {
            assert!(device(h, tm::TALACCA_SCENE));
            fight_all(h, tm::TALACCA_SCENE);
        }),
        (ml::GAZE_OF_THE_SABOTEUR, &|h| {
            talk_to(h, tm::TALACCA_SCENE, tm::COVE_MARK)
        }),
    ];
    for (step, play) in walk {
        if h.state.aht.completed() == target {
            return;
        }
        assert_eq!(h.state.aht.completed(), step);
        play(h);
        assert_eq!(h.state.aht.completed(), step + 1, "{step}");
    }
    assert_eq!(h.state.aht.completed(), target);
}

#[test]
fn aht_urhgan_walk_from_mission_one_to_stirrings_of_war_with_every_fight_real() {
    let mut h = fixture(true);
    to_puppet(&mut h);
    // Walahra's door points to the Jade Sepulcher instead of the 28F wait.
    place(&mut h, tm::WHITEGATE_SCENE);
    let door = pages(&h, tm::WALAHRA_DOOR);
    assert_eq!(door.last().unwrap(), tm::PUPPET_HINT);
    assert!(!door.iter().any(|l| l == tm::PUPPET_NOTE));
    // Puppet in Peril: Gaheel Ja hidden until the door opens the fight.
    place(&mut h, tm::JADE_SCENE);
    let gaheel = ch5::PUPPET_FOES[0].id;
    assert!(!h.state.npc_visible(gaheel));
    assert!(pages(&h, tm::ORNAMENTAL_DOOR)[0].contains("Examine the door again"));
    assert!(device(&mut h, tm::JADE_SCENE));
    assert_eq!(h.state.aht_battlefields.active_index(), Some(3));
    assert!(h.state.npc_visible(gaheel));
    assert_eq!(field_logs(&h).last(), Some(&(3, Event::Entered)));
    let open = h.checkpoint();
    let bytes = open.aht_battlefields.encode().unwrap();
    assert_eq!(&bytes[..8], b"FFXIBCF4");
    assert_eq!(bytes[8], 4, "open index 3");
    assert_eq!(
        cold(&open, tm::JADE_SCENE, true).unwrap().checkpoint(),
        open
    );
    fight(&mut h, gaheel);
    assert_eq!(h.state.aht.completed(), ml::PREVALENCE_OF_PIRATES);
    assert_eq!(field_logs(&h).last(), Some(&(3, Event::Won)));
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
    assert!(line.contains(tm::PUPPET_LOG), "{line}");
    assert!(device(&mut h, tm::JADE_SCENE));
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(pages(&h, tm::ORNAMENTAL_DOOR)[0].contains("empty clearing"));
    // Prevalence of Pirates: the Cutter speaks for its stage now, and grants
    // the permit.
    place(&mut h, tm::ARRAPAGO_SCENE);
    assert!(pages(&h, tm::CUTTER)[0].contains("wave you aboard"));
    talk_to(&mut h, tm::ARRAPAGO_SCENE, tm::CUTTER);
    assert_eq!(h.state.aht.completed(), ml::SHADES_OF_VENGEANCE);
    assert!(h.state.key_items.has(KeyItem::PeriqiaPermit));
    // Shades of Vengeance: three Lamiae; a Continue between two defeats is
    // exact.
    assert!(device(&mut h, tm::PERIQIA_SCENE));
    assert_eq!(h.state.aht_battlefields.active_index(), Some(4));
    let lamiae = ch5::LAMIA_FOES.map(|f| f.id);
    assert!(lamiae.iter().all(|id| h.state.npc_visible(*id)));
    fight(&mut h, lamiae[0]);
    assert_eq!(h.state.aht_battlefields.active_index(), Some(4));
    let mid = h.checkpoint();
    let resumed = cold(&mid, tm::PERIQIA_SCENE, true).unwrap();
    assert_eq!(resumed.checkpoint(), mid);
    assert!(!resumed.state.npc_visible(lamiae[0]) && resumed.state.npc_visible(lamiae[1]));
    fight(&mut h, lamiae[1]);
    fight(&mut h, lamiae[2]);
    assert_eq!(h.state.aht.completed(), ml::IN_THE_BLOOD);
    assert!(!h.state.key_items.has(KeyItem::PeriqiaPermit));
    // 32 and 33 at Naja, 34 at the Cutter (the eye).
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    talk_to(&mut h, tm::ARRAPAGO_SCENE, tm::CUTTER);
    assert_eq!(h.state.aht.completed(), ml::LEGACY_OF_THE_LOST);
    assert!(h.state.key_items.has(KeyItem::PercipientEye));
    // Legacy of the Lost: Gessho and three clones.
    place(&mut h, tm::TALACCA_SCENE);
    assert!(ch5::GESSHO_FOES.iter().all(|f| !h.state.npc_visible(f.id)));
    assert!(device(&mut h, tm::TALACCA_SCENE));
    assert_eq!(h.state.aht_battlefields.active_index(), Some(5));
    fight_all(&mut h, tm::TALACCA_SCENE);
    assert_eq!(h.state.aht.completed(), ml::GAZE_OF_THE_SABOTEUR);
    assert!((0..6).all(|i| h.state.aht_battlefields.won(i)));
    // 36 at the cove's blank target (the dagger), 37 at Naja.
    talk_to(&mut h, tm::TALACCA_SCENE, tm::COVE_MARK);
    assert!(h.state.key_items.has(KeyItem::LuminianDagger));
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::STIRRINGS_OF_WAR);
    assert!(tm::waiting(h.state.aht, tm::Shape::ChapterFive));
    assert_eq!(
        pages(&h, tm::NAJA_SALAHEEM).last().unwrap(),
        tm::STIRRINGS_NOTE
    );
    // The stop holds.
    for spot in &SPOTS[..speakers(tm::WHITEGATE_SCENE).len()] {
        assert!(talk_at(&mut h, spot.1));
    }
    assert_eq!(h.state.aht.completed(), ml::STIRRINGS_OF_WAR);
    assert!(
        tm::status(h.state.aht, tm::Shape::ChapterFive).contains("Stirrings of War (unavailable)")
    );
    let logs = mission_logs(&h);
    let first = ml::STIRRINGS_OF_WAR - logs.len() as u8;
    assert!(first <= ml::LEGACY_OF_THE_LOST);
    assert_eq!(logs, (first..ml::STIRRINGS_OF_WAR).collect::<Vec<_>>());
    assert_eq!(
        h.state.key_items.aht_urhgan_only(),
        tm::expected_keys(ml::STIRRINGS_OF_WAR).unwrap()
    );
    assert_eq!(h.state.cop, Default::default());
    assert_eq!(h.state.zilart, Default::default());
    // The stop Continues cold exactly, twice; the r7 shape refuses it
    // unchanged.
    let stop = h.checkpoint();
    let first = cold(&stop, tm::WHITEGATE_SCENE, true).unwrap();
    assert_eq!(first.checkpoint(), stop);
    assert_eq!(
        cold(&first.checkpoint(), tm::WHITEGATE_SCENE, true)
            .unwrap()
            .checkpoint(),
        stop
    );
    let mut r7 = fixture(false);
    let untouched = r7.checkpoint();
    assert!(r7
        .restore(stop)
        .err()
        .unwrap()
        .contains("beyond Puppet in Peril"));
    assert_eq!(r7.checkpoint(), untouched);
}

/// Lose fight `index` of `scene` by knockout, then by time, then win it.
fn lose_twice_then_win(index: u8, scene: u64, step: u8, device_name: &str) {
    let mut h = at_step(true, step);
    let foes = foes_of(scene);
    // Knocked out: the battlefield is lost, every opponent hides again.
    assert!(device(&mut h, scene));
    engage(&mut h, foes[0].id);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(!h.state.aht_battlefields.won(usize::from(index)));
    assert_eq!(field_logs(&h).last(), Some(&(index, Event::Fell)));
    assert!(foes.iter().all(|f| !h.state.npc_visible(f.id)));
    assert_eq!(h.state.aht.completed(), step);
    rested(&mut h);
    // Out of time: the narrow (BCF4) record with one tick left.
    assert!(device(&mut h, scene));
    let mut cp = h.checkpoint();
    let mut bytes = cp.aht_battlefields.encode().unwrap();
    assert_eq!(&bytes[..8], b"FFXIBCF4");
    assert_eq!(bytes[8], index + 1);
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.aht_battlefields = Ledger::<AhtUrhgan>::decode(&bytes).unwrap();
    h.restore(cp).unwrap();
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert_eq!(field_logs(&h).last(), Some(&(index, Event::TimedOut)));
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
    assert!(line.contains(&format!("examine {device_name}")), "{line}");
    assert!(foes.iter().all(|f| !h.state.npc_visible(f.id)));
    assert_eq!(h.state.aht.completed(), step);
    // A lost record Continues cold exactly; then the third try wins.
    let lost = h.checkpoint();
    assert_eq!(cold(&lost, scene, true).unwrap().checkpoint(), lost);
    assert!(device(&mut h, scene));
    fight_all(&mut h, scene);
    assert_eq!(h.state.aht.completed(), step + 1);
    assert!(h.state.aht_battlefields.won(usize::from(index)));
}

#[test]
fn puppet_in_peril_lost_by_knockout_and_by_time_then_won() {
    lose_twice_then_win(
        3,
        tm::JADE_SCENE,
        ml::PUPPET_IN_PERIL,
        "the Ornamental Door",
    );
}
#[test]
fn shades_of_vengeance_lost_by_knockout_and_by_time_then_won() {
    lose_twice_then_win(
        4,
        tm::PERIQIA_SCENE,
        ml::SHADES_OF_VENGEANCE,
        "the Iron Gate",
    );
}
#[test]
fn legacy_of_the_lost_lost_by_knockout_and_by_time_then_won() {
    lose_twice_then_win(
        5,
        tm::TALACCA_SCENE,
        ml::LEGACY_OF_THE_LOST,
        "the Rock Slab",
    );
}

#[test]
fn chapter_five_steps_cannot_be_taken_out_of_order() {
    let mut h = fixture(true);
    to_puppet(&mut h);
    // At Puppet in Peril: the Cutter, the Iron Gate, the Rock Slab and the
    // cove's blank target do nothing; no 28G opponent can be engaged before
    // its fight opens.
    talk_to(&mut h, tm::ARRAPAGO_SCENE, tm::CUTTER);
    assert!(device(&mut h, tm::PERIQIA_SCENE));
    assert!(device(&mut h, tm::TALACCA_SCENE));
    talk_to(&mut h, tm::TALACCA_SCENE, tm::COVE_MARK);
    assert_eq!(h.state.aht.completed(), ml::PUPPET_IN_PERIL);
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(pages(&h, tm::ROCK_SLAB)[0].contains("weathered"));
    place(&mut h, tm::PERIQIA_SCENE);
    let lamia = ch5::LAMIA_FOES[0].id;
    h.state.player.position = Vec3::new(0., 0., 8.8);
    assert!(!h.state.npc_visible(lamia));
    send(&mut h, Command::SelectTarget(Some(lamia)));
    send(&mut h, Command::Engage);
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    // At Shades of Vengeance without the permit (spent by tampering), the
    // Iron Gate refuses and says why.
    let mut h = at_step(true, ml::SHADES_OF_VENGEANCE);
    h.state.key_items.take(KeyItem::PeriqiaPermit);
    assert!(device(&mut h, tm::PERIQIA_SCENE));
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(pages(&h, tm::IRON_GATE)[0].contains("Without an Assault permit"));
    // At Legacy of the Lost: the jade door, the Iron Gate and the blank
    // target do nothing, Naja and the Cutter repeat themselves.
    let mut h = at_step(true, ml::LEGACY_OF_THE_LOST);
    assert!(device(&mut h, tm::JADE_SCENE));
    assert!(device(&mut h, tm::PERIQIA_SCENE));
    talk_to(&mut h, tm::TALACCA_SCENE, tm::COVE_MARK);
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    talk_to(&mut h, tm::ARRAPAGO_SCENE, tm::CUTTER);
    assert_eq!(h.state.aht.completed(), ml::LEGACY_OF_THE_LOST);
    assert_eq!(h.state.aht_battlefields.active(), None);
}

#[test]
fn periqia_stand_in_devices_answer_once_shades_of_vengeance_is_due() {
    let seal = ch5::DEVICES[0];
    let rune = ch5::DEVICES[1];
    let at_seal = |h: &mut Authority| {
        place_with(
            h,
            tm::CAEDARVA_SCENE,
            &[(seal.id, seal.row, seal.name, Vec3::new(0., 0., -10.))],
        );
        h.state.teleport = None;
        talk_at(h, Vec3::new(0., 0., -9.));
    };
    // Before the mission the seal is dark; at Shades of Vengeance it leaves
    // the host a one-way request for the exact stand-in row.
    let mut h = fixture(true);
    to_puppet(&mut h);
    at_seal(&mut h);
    assert!(h.state.teleport.is_none());
    assert!(pages(&h, seal.id)[0].contains("dark"));
    let mut h = at_step(true, ml::SHADES_OF_VENGEANCE);
    at_seal(&mut h);
    let request = h.state.teleport.clone().unwrap();
    assert_eq!(request.row, ch5::Route::CaedarvaToPeriqia.row());
    assert_eq!(request.destination, tm::PERIQIA_SCENE);
    // The rune always carries the mercenary back.
    place_with(
        &mut h,
        tm::PERIQIA_SCENE,
        &[(rune.id, rune.row, rune.name, Vec3::new(0., 0., -10.))],
    );
    h.state.teleport = None;
    talk_at(&mut h, Vec3::new(0., 0., -9.));
    assert_eq!(
        h.state.teleport.clone().unwrap().row,
        ch5::Route::PeriqiaToCaedarva.row()
    );
    // In the r7 shape the seal is a silent bystander.
    let mut r7 = fixture(false);
    to_puppet(&mut r7);
    at_seal(&mut r7);
    assert!(r7.state.teleport.is_none());
    assert_eq!(pages(&r7, seal.id), vec!["Hello."]);
    // Walking either stand-in row is refused; the walking rows are not.
    for r in ch5::Route::ALL {
        assert_eq!(
            ch5::blocker(r.source_scene(), r.destination_scene()).is_some(),
            r.kind() == ch5::Kind::Assault
        );
    }
}

#[test]
fn chapter_five_needs_its_capability_and_refuses_its_records_elsewhere() {
    // The r7 shape: the line stops at Puppet in Peril; the door is a silent
    // bystander and the Cutter keeps its 28E pages.
    let mut r7 = fixture(false);
    to_puppet(&mut r7);
    assert!(device(&mut r7, tm::JADE_SCENE));
    assert_eq!(r7.state.aht_battlefields.active(), None);
    assert_eq!(pages(&r7, tm::ORNAMENTAL_DOOR), vec!["Hello."]);
    place(&mut r7, tm::ARRAPAGO_SCENE);
    assert_eq!(
        pages(&r7, tm::CUTTER),
        ch3::cutter_pages(ml::PUPPET_IN_PERIL, true, false)
    );
    talk_to(&mut r7, tm::ARRAPAGO_SCENE, tm::CUTTER);
    assert_eq!(r7.state.aht.completed(), ml::PUPPET_IN_PERIL);
    let r7_stop = r7.checkpoint();
    // An r7 stop save Continues exactly in the r8 shape.
    assert_eq!(
        cold(&r7_stop, tm::ARRAPAGO_SCENE, true)
            .unwrap()
            .checkpoint(),
        r7_stop
    );
    // The builder needs the 28F capability and is pre-creation only.
    let mut bare = bard_actions::tests::hostile_fixture(75, true, true, true);
    bare.state.toau_available = true;
    bare.state.toau_missions = true;
    bare.state.toau_chapter_one = true;
    bare.state.toau_chapter_two = true;
    bare.state.toau_chapter_three = true;
    assert!(bare.with_toau_chapter_five(true).is_err());
    // An r8 open Gaheel Ja fight, a save holding the permit and a save past
    // Shades of Vengeance are refused unchanged by r7, r6, r3 and without
    // the policy.
    let mut h = fixture(true);
    to_puppet(&mut h);
    assert!(device(&mut h, tm::JADE_SCENE));
    let open = h.checkpoint();
    fight_all(&mut h, tm::JADE_SCENE);
    talk_to(&mut h, tm::ARRAPAGO_SCENE, tm::CUTTER);
    let permit = h.checkpoint();
    assert!(permit.key_items.has(KeyItem::PeriqiaPermit));
    assert!(device(&mut h, tm::PERIQIA_SCENE));
    fight_all(&mut h, tm::PERIQIA_SCENE);
    let past = h.checkpoint();
    assert_eq!(past.aht.completed(), ml::IN_THE_BLOOD);
    let saves = [
        (open.clone(), tm::JADE_SCENE),
        (permit.clone(), tm::ARRAPAGO_SCENE),
        (past.clone(), tm::PERIQIA_SCENE),
    ];
    for (cp, scene) in saves.clone() {
        for (toau, missions, three, four) in [
            (true, true, true, true),
            (true, true, true, false),
            (true, true, false, false),
            (false, false, false, false),
        ] {
            let mut refuse = fixture(false);
            refuse.state.toau_available = toau;
            refuse.state.toau_missions = missions;
            refuse.state.toau_chapter_three = three;
            refuse.state.toau_chapter_four = four;
            place(&mut refuse, scene);
            let untouched = refuse.checkpoint();
            let err = refuse.restore(cp.clone()).err().unwrap();
            assert!(!err.contains("population identity"), "{err}");
            assert_eq!(refuse.checkpoint(), untouched);
        }
    }
    // All three Continue cold exactly in the r8 shape.
    for (cp, scene) in saves {
        assert_eq!(cold(&cp, scene, true).unwrap().checkpoint(), cp);
    }
    // A Puppet in Peril win with the step still due. Tampering: the permit
    // held before Prevalence of Pirates; progress beyond the r8 stop.
    let mut won_open = open.clone();
    let mut l = Ledger::<AhtUrhgan>::default();
    for i in 0..4 {
        assert!(l.enter(i));
        l.resolve(crate::battlefield::Outcome::Won);
    }
    won_open.aht_battlefields = l;
    // The step in progress may hold its win: the mission may ask for more
    // after its fight (`crate::story_beats`).
    assert!(cold(&won_open, tm::JADE_SCENE, true).is_ok());
    let mut early = open.clone();
    early.aht_battlefields = Ledger::default();
    for i in 0..3 {
        assert!(early.aht_battlefields.enter(i));
        early
            .aht_battlefields
            .resolve(crate::battlefield::Outcome::Won);
    }
    assert_eq!(
        cold(&early, tm::JADE_SCENE, true).unwrap().checkpoint(),
        early
    );
    early.key_items.grant(KeyItem::PeriqiaPermit);
    assert!(cold(&early, tm::JADE_SCENE, true).is_err());
    let mut beyond = open.clone();
    beyond.key_items.grant(KeyItem::PeriqiaPermit);
    let mut all = Ledger::<AhtUrhgan>::default();
    for i in 0..crate::battlefield::AHT_URHGAN.len() {
        assert!(all.enter(i));
        all.resolve(crate::battlefield::Outcome::Won);
    }
    beyond.aht_battlefields = all;
    // 28H: the line now runs on past Stirrings of War.
    while !beyond.aht.finished() {
        let (mut p, mut k) = (beyond.aht, beyond.key_items);
        assert!(p.complete(&mut k, &beyond.aht_battlefields).unwrap());
        (beyond.aht, beyond.key_items) = (p, k);
    }
    assert!(beyond.aht.finished());
    assert!(cold(&beyond, tm::WHITEGATE_SCENE, true)
        .err()
        .unwrap()
        .contains("beyond Stirrings of War"));
}
