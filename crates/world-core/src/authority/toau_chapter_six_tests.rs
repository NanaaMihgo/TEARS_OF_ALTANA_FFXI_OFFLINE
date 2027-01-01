//! Treasures of Aht Urhgan 28H (the `toau-working-r9` shape) through the
//! ordinary Interact and combat commands with no seeded completion: the
//! line from mission 1 to the Ragnarok stop, with every fight of the line
//! fought (the 28G walk, then the Imperial Gears and Amnaf in waves, then
//! Raubahn, his re-raise, Razfahd and Alexander one at a time). Each 28H
//! fight is won and lost (by knockout and by time). Also wrong order
//! (including a later wave or turn before its time), Pherimociel's pointer,
//! the Nyzul Isle stand-in devices, the r8 shape, earlier shapes and
//! policy-off refusals, tampered records and cold Continues (mid-wave and
//! mid-turn included).
//!
//! Analytical fixtures on the 28G pattern: each scene's 28H speakers stand
//! at +2 X, -2 X, -4 Z and +4 Z (a battlefield device last, once), its
//! opponents on a grid from +10 Z, 8 m apart. The capabilities are set on
//! the created state; the walks are exercised by `walk_route` on the staged
//! bundles and by the stage baker.
use super::cop_chapter_five_tests::{engage, fight, rested};
use super::test_walks::walked;
use super::toau_chapter_five_tests as five;
use super::*;
use crate::battlefield::{Event, Ledger};
use crate::key_items::KeyItem;
use crate::mission_line::{self as ml, AhtUrhgan};
use crate::toau_chapter_six as ch6;
use crate::toau_missions as tm;

pub(super) const SPOTS: [(Vec3, Vec3); 4] = [
    (Vec3::new(2., 0., 0.), Vec3::new(1., 0., 0.)),
    (Vec3::new(-2., 0., 0.), Vec3::new(-1., 0., 0.)),
    (Vec3::new(0., 0., -4.), Vec3::new(0., 0., -3.)),
    (Vec3::new(0., 0., 4.), Vec3::new(0., 0., 3.)),
];
const DARKNESS: u8 = 6;
const PLEA: u8 = 7;

pub(super) fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

fn rulude() -> u64 {
    crate::cop_missions::RULUDE_SCENE
}
fn ordinal_of(scene: u64) -> u16 {
    crate::aht_urhgan_zones::zone_by_scene(scene)
        .map(|z| z.area)
        .unwrap_or(crate::cop_missions::RULUDE_AREA)
}
/// The opponents staged in `scene`: both Nyzul Isle fights.
fn foes_of(scene: u64) -> Vec<crate::zilart_zones::Hostile> {
    if scene == tm::NYZUL_SCENE {
        ch6::battlefield_foes(crate::landscapes::NYZUL_ISLE)
            .copied()
            .collect()
    } else {
        vec![]
    }
}
/// The 28H speakers of `scene` (each stage's actor from Stirrings of War,
/// in step order, once), then its battlefield device.
pub(super) fn speakers(scene: u64) -> Vec<(u32, u32, &'static str)> {
    let mut out: Vec<(u32, u32, &'static str)> = Vec::new();
    let named = |id: u32| -> (u32, &'static str) {
        crate::aht_urhgan_zones::WHITEGATE_RESIDENTS
            .iter()
            .find(|r| r.id == id)
            .map(|r| (r.row, r.name))
            .or_else(|| {
                tm::SESSION_SPEAKERS
                    .iter()
                    .chain(&ch6::SESSION_SPEAKERS)
                    .chain(&crate::toau_chapter_three::SESSION_SPEAKERS)
                    .find(|a| a.id == id)
                    .map(|a| (a.row, a.name))
            })
            .unwrap()
    };
    for s in tm::STAGES
        .iter()
        .filter(|s| s.scene == scene && s.step >= ml::STIRRINGS_OF_WAR)
    {
        if out.iter().all(|(id, ..)| *id != s.actor) {
            let (row, name) = named(s.actor);
            out.push((s.actor, row, name));
        }
    }
    if scene == tm::NYZUL_SCENE {
        let d = ch6::NYZUL_MARK;
        out.push((d.id, d.row, d.name));
    }
    assert!(out.len() <= SPOTS.len());
    out
}

/// Stand in `scene`: its speakers at their spots, its opponents on a grid
/// from +10 Z, and (`extra`) any further interactable (a device or
/// Pherimociel).
pub(super) fn place_with(h: &mut Authority, scene: u64, extra: &[(u32, u32, &str, Vec3)]) {
    use crate::area::{Actor, Binding, Definition, Role};
    let binding = Binding {
        scene,
        area_ordinal: ordinal_of(scene),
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
    for (i, f) in foes_of(scene).into_iter().enumerate() {
        let home = Vec3::new(-20. + 8. * (i % 6) as f32, 0., 10. + 8. * (i / 6) as f32);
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
pub(super) fn place(h: &mut Authority, scene: u64) {
    place_with(h, scene, &[]);
}

/// The 28H shape (`chapter_six`), or the 28G (`toau-working-r8`) shape.
pub(super) fn fixture(chapter_six: bool) -> Authority {
    let mut h = five::fixture(true);
    h.state.toau_chapter_six = chapter_six;
    h
}

pub(super) fn talk_at(h: &mut Authority, at: Vec3) -> bool {
    h.state.player.position = at;
    let opened = send(h, Command::Interact);
    send(h, Command::CloseDialogue);
    opened
}
pub(super) fn talk_to(h: &mut Authority, scene: u64, actor: u32) {
    place(h, scene);
    let i = speakers(scene)
        .iter()
        .position(|(id, ..)| *id == actor)
        .unwrap();
    assert!(talk_at(h, SPOTS[i].1));
}
pub(super) fn pages(h: &Authority, id: u32) -> Vec<String> {
    h.state
        .npcs
        .iter()
        .find(|n| n.id == id)
        .unwrap()
        .pages
        .clone()
}
pub(super) fn mission_logs(h: &Authority) -> Vec<u8> {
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
fn cold(cp: &Checkpoint, scene: u64, chapter_six: bool) -> Result<Authority, String> {
    let mut h = fixture(chapter_six);
    place(&mut h, scene);
    h.restore(cp.clone())?;
    Ok(h)
}
/// Examine Nyzul Isle's blank target.
pub(super) fn mark(h: &mut Authority) -> bool {
    if h.state.area.as_ref().unwrap().binding().scene != tm::NYZUL_SCENE {
        place(h, tm::NYZUL_SCENE);
    }
    let i = speakers(tm::NYZUL_SCENE)
        .iter()
        .position(|(a, ..)| *a == ch6::NYZUL_MARK.id)
        .unwrap();
    talk_at(h, SPOTS[i].1)
}
fn visible(h: &Authority, foes: &[crate::zilart_zones::Hostile]) -> Vec<bool> {
    foes.iter().map(|f| h.state.npc_visible(f.id)).collect()
}

/// Missions 1 to 37 unseeded with every earlier fight won (the 28G walk),
/// then Naja's Stirrings of War stage: the line stands at `target`, one of
/// the 28H steps up to the stop.
pub(super) fn to_step(h: &mut Authority, target: u8) {
    if h.state.aht.completed() < ml::STIRRINGS_OF_WAR {
        to_stirrings(h);
    }
    from_stirrings(h, target);
}
fn to_stirrings(h: &mut Authority) {
    five::to_step(h, ml::PATH_OF_BLOOD);
    talk_to(h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::STIRRINGS_OF_WAR);
}
/// A fresh [`fixture`] (`chapter_six`) walked to Path of Blood, once per
/// test process (see `test_walks`).
fn at_blood(chapter_six: bool) -> Authority {
    walked!("at_blood", chapter_six, || {
        let mut h = fixture(chapter_six);
        five::to_step(&mut h, ml::PATH_OF_BLOOD);
        h
    })
}
/// [`to_step`] from a fresh [`fixture`] (`chapter_six`), walked once per
/// test process.
fn at_step(chapter_six: bool, target: u8) -> Authority {
    walked!("at_step", (chapter_six, target), || {
        let mut h = walked!("at_stirrings", chapter_six, || {
            let mut h = at_blood(chapter_six);
            talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
            assert_eq!(h.state.aht.completed(), ml::STIRRINGS_OF_WAR);
            h
        });
        from_stirrings(&mut h, target);
        h
    })
}
fn from_stirrings(h: &mut Authority, target: u8) {
    type Play = dyn Fn(&mut Authority);
    let walk: [(u8, &Play); 7] = [
        (ml::STIRRINGS_OF_WAR, &|h| {
            talk_to(h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM)
        }),
        (ml::ALLIED_RUMBLINGS, &|h| {
            talk_to(h, rulude(), tm::AUDIENCE_CHAMBER_DOOR.id)
        }),
        (ml::UNRAVELING_REASON, &|h| {
            talk_to(h, tm::WAJAOM_SCENE, tm::LEYPOINT)
        }),
        (ml::LIGHT_OF_JUDGMENT, &|h| {
            talk_to(h, tm::WHITEGATE_SCENE, tm::RODIN_COMIDIN)
        }),
        (ml::PATH_OF_DARKNESS, &|h| {
            assert!(mark(h));
            for f in ch6::DARKNESS_FOES {
                fight(h, f.id);
            }
        }),
        (ml::FANGS_OF_THE_LION, &|h| {
            talk_to(h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM)
        }),
        (ml::NASHMEIRAS_PLEA, &|h| {
            assert!(mark(h));
            for f in ch6::PLEA_FOES {
                fight(h, f.id);
            }
        }),
    ];
    for (step, play) in walk {
        if h.state.aht.completed() == target {
            return;
        }
        if step < h.state.aht.completed() {
            continue;
        }
        assert_eq!(h.state.aht.completed(), step);
        play(h);
        assert_eq!(h.state.aht.completed(), step + 1, "{step}");
    }
    assert_eq!(h.state.aht.completed(), target);
}

#[test]
fn aht_urhgan_walk_from_mission_one_to_ragnarok_with_every_fight_real() {
    let mut h = at_blood(true);
    // Path of Blood's speaker offers Stirrings of War instead of the 28G
    // wait.
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::STIRRINGS_OF_WAR);
    let naja = pages(&h, tm::NAJA_SALAHEEM);
    assert_eq!(naja, vec![tm::stage(ml::STIRRINGS_OF_WAR).unwrap().prompt]);
    // 38 at Naja: the summons.
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::ALLIED_RUMBLINGS);
    assert!(h.state.key_items.has(KeyItem::AlliedCouncilSummons));
    // 39 at the palace doors, which keep the summons.
    talk_to(&mut h, rulude(), tm::AUDIENCE_CHAMBER_DOOR.id);
    assert_eq!(h.state.aht.completed(), ml::UNRAVELING_REASON);
    assert!(!h.state.key_items.has(KeyItem::AlliedCouncilSummons));
    // 40: Pherimociel points to the Leypoint and completes nothing.
    let pher = crate::cop_missions::PHERIMOCIEL;
    place_with(
        &mut h,
        rulude(),
        &[(pher.id, pher.row, pher.name, Vec3::new(0., 0., -10.))],
    );
    assert_eq!(pages(&h, pher.id), vec![ch6::PHERIMOCIEL_POINTER]);
    talk_at(&mut h, Vec3::new(0., 0., -9.));
    assert_eq!(h.state.aht.completed(), ml::UNRAVELING_REASON);
    talk_to(&mut h, tm::WAJAOM_SCENE, tm::LEYPOINT);
    assert_eq!(h.state.aht.completed(), ml::LIGHT_OF_JUDGMENT);
    // Pherimociel is Promathia's again.
    place_with(
        &mut h,
        rulude(),
        &[(pher.id, pher.row, pher.name, Vec3::new(0., 0., -10.))],
    );
    assert_eq!(pages(&h, pher.id), vec!["Hello."]);
    // 41 at Rodin-Comidin: the route.
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::RODIN_COMIDIN);
    assert_eq!(h.state.aht.completed(), ml::PATH_OF_DARKNESS);
    assert!(h.state.key_items.has(KeyItem::NyzulIsleRoute));
    // Path of Darkness: every opponent hidden until the mark opens it, then
    // a wave at a time.
    place(&mut h, tm::NYZUL_SCENE);
    let dark = ch6::DARKNESS_FOES;
    assert!(visible(&h, &dark).iter().all(|v| !v));
    assert!(pages(&h, tm::NYZUL_MARK)[0].contains("Examine the mark again"));
    assert!(mark(&mut h));
    assert_eq!(
        h.state.aht_battlefields.active_index(),
        Some(usize::from(DARKNESS))
    );
    assert_eq!(field_logs(&h).last(), Some(&(DARKNESS, Event::Entered)));
    assert_eq!(
        visible(&h, &dark),
        [true, true, true, true, false, false, false, false]
    );
    let bytes = h.checkpoint().aht_battlefields.encode().unwrap();
    assert_eq!(&bytes[..8], b"FFXIBCF4");
    assert_eq!(bytes[8], DARKNESS + 1);
    for f in &dark[..4] {
        fight(&mut h, f.id);
    }
    assert_eq!(
        visible(&h, &dark),
        [false, false, false, false, true, true, true, false]
    );
    for f in &dark[4..7] {
        fight(&mut h, f.id);
    }
    assert_eq!(
        visible(&h, &dark),
        [false, false, false, false, false, false, false, true]
    );
    fight(&mut h, dark[7].id);
    assert_eq!(h.state.aht.completed(), ml::FANGS_OF_THE_LION);
    assert!(!h.state.key_items.has(KeyItem::NyzulIsleRoute));
    assert_eq!(field_logs(&h).last(), Some(&(DARKNESS, Event::Won)));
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
    assert!(line.contains(tm::DARKNESS_LOG), "{line}");
    assert!(pages(&h, tm::NYZUL_MARK)[0].contains("Amnaf is gone"));
    // 43 at Naja: the mirror.
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::NASHMEIRAS_PLEA);
    assert!(h.state.key_items.has(KeyItem::MythrilMirror));
    // Nashmeira's Plea: one opponent at a time, Alexander last.
    let plea = ch6::PLEA_FOES;
    assert!(mark(&mut h));
    assert_eq!(
        h.state.aht_battlefields.active_index(),
        Some(usize::from(PLEA))
    );
    for (i, f) in plea.iter().enumerate() {
        let shown = visible(&h, &plea);
        assert_eq!(
            shown,
            (0..plea.len()).map(|j| j == i).collect::<Vec<_>>(),
            "turn {i}"
        );
        fight(&mut h, f.id);
    }
    assert_eq!(h.state.aht.completed(), ml::RAGNAROK);
    assert_eq!(field_logs(&h).last(), Some(&(PLEA, Event::Won)));
    assert!((0..8).all(|i| h.state.aht_battlefields.won(i)));
    assert!(tm::waiting(h.state.aht, tm::Shape::ChapterSix));
    place(&mut h, tm::NYZUL_SCENE);
    assert_eq!(pages(&h, tm::NYZUL_MARK).last().unwrap(), tm::RAGNAROK_NOTE);
    // The stop holds.
    mark(&mut h);
    for scene in [tm::WHITEGATE_SCENE, rulude(), tm::WAJAOM_SCENE] {
        place(&mut h, scene);
        for spot in &SPOTS[..speakers(scene).len()] {
            talk_at(&mut h, spot.1);
        }
    }
    assert_eq!(h.state.aht.completed(), ml::RAGNAROK);
    assert!(tm::status(h.state.aht, tm::Shape::ChapterSix).contains("Ragnarok (unavailable)"));
    let logs = mission_logs(&h);
    let first = ml::RAGNAROK - logs.len() as u8;
    assert_eq!(logs, (first..ml::RAGNAROK).collect::<Vec<_>>());
    assert_eq!(
        h.state.key_items.aht_urhgan_only(),
        tm::expected_keys(ml::RAGNAROK).unwrap()
    );
    assert_eq!(h.state.cop, Default::default());
    assert_eq!(h.state.zilart, Default::default());
    // The stop Continues cold exactly, twice; the r8 shape refuses it
    // unchanged.
    place(&mut h, tm::NYZUL_SCENE);
    let stop = h.checkpoint();
    let again = cold(&stop, tm::NYZUL_SCENE, true).unwrap();
    assert_eq!(again.checkpoint(), stop);
    assert_eq!(
        cold(&again.checkpoint(), tm::NYZUL_SCENE, true)
            .unwrap()
            .checkpoint(),
        stop
    );
    let mut r8 = fixture(false);
    let untouched = r8.checkpoint();
    assert!(r8
        .restore(stop)
        .err()
        .unwrap()
        .contains("beyond Stirrings of War"));
    assert_eq!(r8.checkpoint(), untouched);
}

/// Lose fight `index` by knockout, then by time, then win it.
fn lose_twice_then_win(index: u8, step: u8, foes: &[crate::zilart_zones::Hostile]) {
    let mut h = at_step(true, step);
    // Knocked out: the battlefield is lost, every opponent hides again.
    assert!(mark(&mut h));
    engage(&mut h, foes[0].id);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(!h.state.aht_battlefields.won(usize::from(index)));
    assert_eq!(field_logs(&h).last(), Some(&(index, Event::Fell)));
    assert!(foes.iter().all(|f| !h.state.npc_visible(f.id)));
    assert_eq!(h.state.aht.completed(), step);
    rested(&mut h);
    // Out of time after the first defeat: the narrow (BCF4) record with one
    // tick left; the defeat is forgotten with the fight.
    assert!(mark(&mut h));
    fight(&mut h, foes[0].id);
    let mut cp = h.checkpoint();
    let mut bytes = cp.aht_battlefields.encode().unwrap();
    assert_eq!(&bytes[..8], b"FFXIBCF4");
    assert_eq!(bytes[8], index + 1);
    assert_eq!(bytes[13], 1, "one defeat recorded");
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
    assert!(
        line.contains("examine the blank target on Nyzul Isle"),
        "{line}"
    );
    assert!(foes.iter().all(|f| !h.state.npc_visible(f.id)));
    assert_eq!(h.state.aht.completed(), step);
    // The route is kept by a lost Path of Darkness.
    if step == ml::PATH_OF_DARKNESS {
        assert!(h.state.key_items.has(KeyItem::NyzulIsleRoute));
    }
    // A lost record Continues cold exactly; then the third try wins.
    let lost = h.checkpoint();
    assert_eq!(
        cold(&lost, tm::NYZUL_SCENE, true).unwrap().checkpoint(),
        lost
    );
    assert!(mark(&mut h));
    for f in foes {
        fight(&mut h, f.id);
    }
    assert_eq!(h.state.aht.completed(), step + 1);
    assert!(h.state.aht_battlefields.won(usize::from(index)));
}

#[test]
fn path_of_darkness_lost_by_knockout_and_by_time_then_won() {
    lose_twice_then_win(DARKNESS, ml::PATH_OF_DARKNESS, &ch6::DARKNESS_FOES);
}
#[test]
fn nashmeiras_plea_lost_by_knockout_and_by_time_then_won() {
    lose_twice_then_win(PLEA, ml::NASHMEIRAS_PLEA, &ch6::PLEA_FOES);
}

#[test]
fn waves_and_turns_continue_cold_exactly_mid_fight() {
    // Path of Darkness after two Gears: the first wave still stands in part,
    // and the second is hidden, before and after a cold Continue.
    let mut h = at_step(true, ml::PATH_OF_DARKNESS);
    let dark = ch6::DARKNESS_FOES;
    assert!(mark(&mut h));
    fight(&mut h, dark[0].id);
    fight(&mut h, dark[1].id);
    let mid = h.checkpoint();
    let resumed = cold(&mid, tm::NYZUL_SCENE, true).unwrap();
    assert_eq!(resumed.checkpoint(), mid);
    let shown = [false, false, true, true, false, false, false, false];
    assert_eq!(visible(&resumed, &dark), shown);
    assert_eq!(visible(&h, &dark), shown);
    // Mid second wave.
    fight(&mut h, dark[2].id);
    fight(&mut h, dark[3].id);
    fight(&mut h, dark[4].id);
    let mid = h.checkpoint();
    let resumed = cold(&mid, tm::NYZUL_SCENE, true).unwrap();
    assert_eq!(resumed.checkpoint(), mid);
    assert_eq!(
        visible(&resumed, &dark),
        [false, false, false, false, false, true, true, false]
    );
    // Nashmeira's Plea after Raubahn's first stand: his re-raise is next.
    let mut h = at_step(true, ml::NASHMEIRAS_PLEA);
    let plea = ch6::PLEA_FOES;
    assert!(mark(&mut h));
    fight(&mut h, plea[0].id);
    let mid = h.checkpoint();
    let resumed = cold(&mid, tm::NYZUL_SCENE, true).unwrap();
    assert_eq!(resumed.checkpoint(), mid);
    assert_eq!(visible(&resumed, &plea), [false, true, false, false]);
    // The r8 shape refuses the open fight unchanged.
    let mut r8 = fixture(false);
    place(&mut r8, tm::NYZUL_SCENE);
    let untouched = r8.checkpoint();
    assert!(r8.restore(mid).is_err());
    assert_eq!(r8.checkpoint(), untouched);
}

#[test]
fn chapter_six_steps_cannot_be_taken_out_of_order() {
    let mut h = at_step(true, ml::STIRRINGS_OF_WAR);
    // At Stirrings of War: the doors, the Leypoint, Rodin-Comidin and the
    // mark do nothing; no Nyzul Isle opponent can be engaged.
    talk_to(&mut h, rulude(), tm::AUDIENCE_CHAMBER_DOOR.id);
    talk_to(&mut h, tm::WAJAOM_SCENE, tm::LEYPOINT);
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::RODIN_COMIDIN);
    mark(&mut h);
    assert_eq!(h.state.aht.completed(), ml::STIRRINGS_OF_WAR);
    assert_eq!(h.state.aht_battlefields.active(), None);
    let amnaf = ch6::DARKNESS_FOES[7].id;
    assert!(!h.state.npc_visible(amnaf));
    h.state.player.position =
        h.state.area.as_ref().unwrap().actor(amnaf).unwrap().home - Vec3::X * 1.2;
    send(&mut h, Command::SelectTarget(Some(amnaf)));
    send(&mut h, Command::Engage);
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    // At Path of Darkness without the route (spent by tampering) the mark
    // refuses and says why.
    let mut h = at_step(true, ml::PATH_OF_DARKNESS);
    h.state.key_items.take(KeyItem::NyzulIsleRoute);
    mark(&mut h);
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(pages(&h, tm::NYZUL_MARK)[0].contains("Without Rodin-Comidin's route"));
    // With it, a second-wave Gear or Amnaf cannot be engaged while the first
    // wave stands.
    h.state.key_items.grant(KeyItem::NyzulIsleRoute);
    assert!(mark(&mut h));
    for later in [ch6::DARKNESS_FOES[4].id, amnaf] {
        assert!(!h.state.npc_visible(later));
        h.state.player.position =
            h.state.area.as_ref().unwrap().actor(later).unwrap().home - Vec3::X * 1.2;
        send(&mut h, Command::SelectTarget(Some(later)));
        send(&mut h, Command::Engage);
        assert!(h.state.practice.is_none_or(|r| !r.active()));
    }
    // At Nashmeira's Plea: Alexander cannot be engaged before his turn;
    // Rodin-Comidin, the Leypoint and Naja repeat themselves.
    let mut h = at_step(true, ml::NASHMEIRAS_PLEA);
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::RODIN_COMIDIN);
    talk_to(&mut h, tm::WAJAOM_SCENE, tm::LEYPOINT);
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::NASHMEIRAS_PLEA);
    assert!(mark(&mut h));
    let alexander = ch6::PLEA_FOES[3].id;
    assert!(!h.state.npc_visible(alexander));
    h.state.player.position = h
        .state
        .area
        .as_ref()
        .unwrap()
        .actor(alexander)
        .unwrap()
        .home
        - Vec3::X * 1.2;
    send(&mut h, Command::SelectTarget(Some(alexander)));
    send(&mut h, Command::Engage);
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    assert_eq!(h.state.aht.completed(), ml::NASHMEIRAS_PLEA);
}

#[test]
fn nyzul_stand_in_devices_answer_once_path_of_darkness_is_due() {
    let portal = ch6::DEVICES[0];
    let rune = ch6::DEVICES[1];
    let at_portal = |h: &mut Authority| {
        place_with(
            h,
            tm::ALZADAAL_SCENE,
            &[(portal.id, portal.row, portal.name, Vec3::new(0., 0., -10.))],
        );
        h.state.teleport = None;
        talk_at(h, Vec3::new(0., 0., -9.));
    };
    // Before the mission the portal is dark; at Path of Darkness it leaves
    // the host a one-way request for the exact stand-in row.
    let mut h = at_step(true, ml::LIGHT_OF_JUDGMENT);
    at_portal(&mut h);
    assert!(h.state.teleport.is_none());
    assert!(pages(&h, portal.id)[0].contains("dark"));
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::RODIN_COMIDIN);
    at_portal(&mut h);
    let request = h.state.teleport.clone().unwrap();
    assert_eq!(request.row, ch6::Route::AlzadaalToNyzul.row());
    assert_eq!(request.destination, tm::NYZUL_SCENE);
    // The rune always carries the mercenary back.
    place_with(
        &mut h,
        tm::NYZUL_SCENE,
        &[(rune.id, rune.row, rune.name, Vec3::new(0., 0., -10.))],
    );
    h.state.teleport = None;
    talk_at(&mut h, Vec3::new(0., 0., -9.));
    assert_eq!(
        h.state.teleport.clone().unwrap().row,
        ch6::Route::NyzulToAlzadaal.row()
    );
    // In the r8 shape the portal is a silent bystander.
    let mut r8 = at_blood(false);
    at_portal(&mut r8);
    assert!(r8.state.teleport.is_none());
    assert_eq!(pages(&r8, portal.id), vec!["Hello."]);
    // Walking either stand-in row is refused.
    for r in ch6::Route::ALL {
        assert!(ch6::blocker(r.source_scene(), r.destination_scene()).is_some());
    }
}

#[test]
fn chapter_six_needs_its_capability_and_refuses_its_records_elsewhere() {
    // The r8 shape: the line stops at Stirrings of War; Naja names the wait
    // and does not offer the 28H stage; the 28H speakers are silent.
    let mut r8 = at_blood(false);
    talk_to(&mut r8, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(r8.state.aht.completed(), ml::STIRRINGS_OF_WAR);
    talk_to(&mut r8, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(r8.state.aht.completed(), ml::STIRRINGS_OF_WAR);
    assert!(!r8.state.key_items.has(KeyItem::AlliedCouncilSummons));
    assert_eq!(
        pages(&r8, tm::NAJA_SALAHEEM).last().unwrap(),
        tm::STIRRINGS_NOTE
    );
    assert_eq!(pages(&r8, tm::RODIN_COMIDIN), vec!["Hello."]);
    mark(&mut r8);
    assert_eq!(pages(&r8, tm::NYZUL_MARK), vec!["Hello."]);
    let r8_stop = r8.checkpoint();
    // An r8 stop save Continues exactly in the r9 shape.
    assert_eq!(
        cold(&r8_stop, tm::NYZUL_SCENE, true).unwrap().checkpoint(),
        r8_stop
    );
    // The builder needs the 28G capability and is pre-creation only.
    let mut bare = bard_actions::tests::hostile_fixture(75, true, true, true);
    bare.state.toau_available = true;
    bare.state.toau_missions = true;
    bare.state.toau_chapter_one = true;
    bare.state.toau_chapter_two = true;
    bare.state.toau_chapter_three = true;
    bare.state.toau_chapter_four = true;
    assert!(bare.with_toau_chapter_six(true).is_err());
    // A save holding the summons, an open Path of Darkness and a save past
    // it are refused unchanged by r8, r7 and without the policy.
    let mut h = at_step(true, ml::ALLIED_RUMBLINGS);
    let summons = h.checkpoint();
    assert!(summons.key_items.has(KeyItem::AlliedCouncilSummons));
    to_step(&mut h, ml::PATH_OF_DARKNESS);
    assert!(mark(&mut h));
    let open = h.checkpoint();
    for f in ch6::DARKNESS_FOES {
        fight(&mut h, f.id);
    }
    let past = h.checkpoint();
    assert_eq!(past.aht.completed(), ml::FANGS_OF_THE_LION);
    let saves = [
        (summons.clone(), tm::WHITEGATE_SCENE),
        (open.clone(), tm::NYZUL_SCENE),
        (past.clone(), tm::NYZUL_SCENE),
    ];
    for (cp, scene) in saves.clone() {
        for (toau, missions, chapter_five, four) in [
            (true, true, true, true),
            (true, true, false, true),
            (true, true, false, false),
            (false, false, false, false),
        ] {
            let mut refuse = fixture(false);
            refuse.state.toau_available = toau;
            refuse.state.toau_missions = missions;
            refuse.state.toau_chapter_five = chapter_five;
            refuse.state.toau_chapter_four = four;
            place(&mut refuse, scene);
            let untouched = refuse.checkpoint();
            let err = refuse.restore(cp.clone()).err().unwrap();
            assert!(!err.contains("population identity"), "{err}");
            assert_eq!(refuse.checkpoint(), untouched);
        }
    }
    // All three Continue cold exactly in the r9 shape.
    for (cp, scene) in saves {
        assert_eq!(cold(&cp, scene, true).unwrap().checkpoint(), cp);
    }
    // A Path of Darkness win with the step still due. Tampering: the route
    // held before Light of Judgment; progress beyond the r9 stop.
    let mut won_open = open.clone();
    let mut l = Ledger::<AhtUrhgan>::default();
    for i in 0..=usize::from(DARKNESS) {
        assert!(l.enter(i));
        l.resolve(crate::battlefield::Outcome::Won);
    }
    won_open.aht_battlefields = l;
    // The step in progress may hold its win: the mission may ask for more
    // after its fight (`crate::story_beats`).
    assert!(cold(&won_open, tm::NYZUL_SCENE, true).is_ok());
    let mut early = summons.clone();
    early.key_items.grant(KeyItem::NyzulIsleRoute);
    assert!(cold(&early, tm::WHITEGATE_SCENE, true).is_err());
    let mut beyond = past.clone();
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
    assert!(cold(&beyond, tm::WHITEGATE_SCENE, true)
        .err()
        .unwrap()
        .contains("beyond Ragnarok"));
}
