//! Treasures of Aht Urhgan 28D (the `toau-working-r4` shape) through the
//! ordinary Interact and combat commands with no seeded completion: the
//! line from mission 1 to The Black Coffin stop, Royal Puppeteer's acid
//! dropped by a Great Ameretat, and 13 Lost Kingdom's Jazaraat fought at his
//! Headstone (won, lost by knockout and by time). Also wrong order, the r3
//! shape and policy-off refusals, tampered records and cold Continues
//! (mid-fight included).
//!
//! Analytical fixtures on the 28B pattern: each scene's speakers stand at
//! +2 X (and a second at -2 X), Jazaraat's Headstone at +2 X in Caedarva Mire
//! with Jazaraat at +10 Z, and a Great Ameretat at +10 Z in Aydeewa. The
//! capabilities are set on the created state; the route devices and the
//! walks are exercised by the host tests (`toau_chapter_two_host_tests`).
use super::cop_chapter_five_tests::{engage, fight, rested};
use super::*;
use crate::battlefield::{Event, Ledger};
use crate::key_items::KeyItem;
use crate::mission_line::{self as ml, AhtUrhgan};
use crate::toau_chapter_two as ch2;
use crate::toau_missions as tm;

const JAZARAAT: u32 = ch2::JAZARAAT_FOES[0].id;

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

/// The Great Ameretat that yields the acid.
fn ameretat() -> crate::zilart_zones::Hostile {
    *ch2::AYDEEWA_HOSTILES
        .iter()
        .find(|h| ch2::acid_source(crate::landscapes::AYDEEWA_SUBTERRANE, h.id))
        .expect("a Great Ameretat")
}

/// The speakers of `scene` (each stage's actor, in step order, once).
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
                    .chain(&crate::toau_chapter_three::SESSION_SPEAKERS)
                    .find(|a| a.id == id)
                    .map(|a| (a.row, a.name))
            })
            .unwrap()
    };
    // The 28F speaker (the Walahra Temple door) is not staged in this shape,
    // nor is the 28H one (Rodin-Comidin).
    for s in tm::STAGES.iter().filter(|s| {
        s.scene == scene
            && s.actor != tm::RODIN_COMIDIN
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
    out
}

/// Stand in `scene`: its speakers at +2 X / -2 X, and its hostile at +10 Z.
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
        .zip([2., -2.])
        .map(|((id, row, name), x)| actor(id, row, name, Vec3::new(x, 0., 0.), Role::Interactable))
        .collect::<Vec<_>>();
    let foe = if scene == tm::CAEDARVA_SCENE {
        Some(ch2::JAZARAAT_FOES[0])
    } else if scene == ch2::AYDEEWA_SUBTERRANE.scene {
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

/// `chapter_two` false is the 28C (`toau-working-r3`) shape.
fn fixture(chapter_two: bool) -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.toau_available = true;
    h.state.toau_missions = true;
    h.state.toau_chapter_one = true;
    h.state.toau_chapter_two = chapter_two;
    place(&mut h, tm::WHITEGATE_SCENE);
    h
}

/// Stand at `x` (+1 by the first speaker, -1 by the second), talk, close.
fn talk_at(h: &mut Authority, x: f32) -> bool {
    h.state.player.position = Vec3::new(x, 0., 0.);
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
    assert!(talk_at(h, [1., -1.][i]));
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

/// A cold restore of `cp` standing in `scene` with the r4 (or r3) shape.
fn cold(cp: &Checkpoint, scene: u64, chapter_two: bool) -> Result<Authority, String> {
    let mut h = fixture(chapter_two);
    place(&mut h, scene);
    h.restore(cp.clone())?;
    Ok(h)
}

/// Every speaker of missions 1 to 8, in order: the 28C walk.
fn chapter_one(h: &mut Authority) {
    for step in 0..ml::UNDERSEA_SCOUTING {
        let s = tm::stage(step).unwrap();
        talk_to(h, s.scene, s.actor);
        assert_eq!(h.state.aht.completed(), step + 1, "{}", s.prompt);
    }
}

/// Defeat the Great Ameretat (respawned fresh for each round).
fn hunt(h: &mut Authority) {
    place(h, ch2::AYDEEWA_SUBTERRANE.scene);
    fight(h, ameretat().id);
}

/// Examine Jazaraat's Headstone in Caedarva Mire.
fn headstone(h: &mut Authority) -> bool {
    if h.state.area.as_ref().unwrap().binding().scene != tm::CAEDARVA_SCENE {
        place(h, tm::CAEDARVA_SCENE);
    }
    talk_at(h, 1.)
}

/// Missions 1 to 12 unseeded: the line waits at Lost Kingdom with the vial.
fn to_lost_kingdom(h: &mut Authority) {
    chapter_one(h);
    // 9 at the Alzadaal speaker, 10 and 11 at Naja.
    talk_to(h, tm::ALZADAAL_SCENE, tm::UNDERSEA_SPEAKER);
    assert!(h.state.key_items.has(KeyItem::AstralCompass));
    talk_to(h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    talk_to(h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::ROYAL_PUPPETEER);
    // 12: the acid comes only from a Great Ameretat, once.
    talk_to(h, tm::NASHMAU_SCENE, tm::PYOPYOROON);
    assert_eq!(h.state.aht.completed(), ml::ROYAL_PUPPETEER);
    assert_eq!(pages(h, tm::PYOPYOROON), vec![tm::ACID_REQUEST]);
    hunt(h);
    assert!(h.state.key_items.has(KeyItem::JodysAcid));
    assert!(h
        .state
        .battle
        .entries()
        .iter()
        .any(|e| matches!(e.kind, crate::battle::Kind::AhtUrhganAcid)));
    talk_to(h, tm::NASHMAU_SCENE, tm::PYOPYOROON);
    assert_eq!(h.state.aht.completed(), ml::LOST_KINGDOM);
    let k = h.state.key_items;
    assert!(!k.has(KeyItem::JodysAcid) && k.has(KeyItem::VialOfSpectralScent));
}

#[test]
fn aht_urhgan_walk_from_mission_one_to_the_black_coffin_with_jazaraat_real() {
    let mut h = fixture(true);
    to_lost_kingdom(&mut h);
    // Jazaraat is hidden until his Headstone opens the battlefield.
    place(&mut h, tm::CAEDARVA_SCENE);
    assert!(!h.state.npc_visible(JAZARAAT));
    assert!(pages(&h, ch2::HEADSTONE.id)[0].contains("call out Jazaraat"));
    // Talking to Naja meanwhile changes nothing.
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::LOST_KINGDOM);
    // A mid-mission save Continues cold exactly, twice.
    place(&mut h, tm::CAEDARVA_SCENE);
    let mid = h.checkpoint();
    let first = cold(&mid, tm::CAEDARVA_SCENE, true).unwrap();
    assert_eq!(first.checkpoint(), mid);
    assert_eq!(
        cold(&first.checkpoint(), tm::CAEDARVA_SCENE, true)
            .unwrap()
            .checkpoint(),
        mid
    );
    // The Headstone opens the fight; a second examine opens nothing more.
    assert!(headstone(&mut h));
    assert_eq!(h.state.aht_battlefields.active_index(), Some(0));
    assert!(h.state.npc_visible(JAZARAAT));
    assert_eq!(field_logs(&h), vec![(0, Event::Entered)]);
    assert!(pages(&h, ch2::HEADSTONE.id)[0].contains("risen"));
    assert!(headstone(&mut h));
    assert_eq!(field_logs(&h).len(), 1);
    // The open fight Continues cold exactly (BCF4) with Jazaraat standing.
    let open = h.checkpoint();
    assert_eq!(&open.aht_battlefields.encode().unwrap()[..8], b"FFXIBCF4");
    let resumed = cold(&open, tm::CAEDARVA_SCENE, true).unwrap();
    assert_eq!(resumed.checkpoint(), open);
    assert!(resumed.state.npc_visible(JAZARAAT));
    // The win completes Lost Kingdom with the coin in the same commit.
    fight(&mut h, JAZARAAT);
    assert_eq!(h.state.aht.completed(), ml::THE_DOLPHIN_CREST);
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(h.state.aht_battlefields.won(0));
    assert!(h.state.key_items.has(KeyItem::EphramadianGoldCoin));
    assert_eq!(field_logs(&h).last(), Some(&(0, Event::Won)));
    assert_eq!(mission_logs(&h).last(), Some(&ml::LOST_KINGDOM));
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
        line.contains("Lost Kingdom complete") && line.contains("Ephramadian Gold Coin"),
        "{line}"
    );
    // Jazaraat no longer shows and nothing reopens.
    assert!(!h.state.npc_visible(JAZARAAT));
    assert!(headstone(&mut h));
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(pages(&h, ch2::HEADSTONE.id)[0].contains("coin"));
    // 14 at Naja; then the stop holds at The Black Coffin.
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::THE_BLACK_COFFIN);
    assert!(tm::waiting(h.state.aht, tm::Shape::ChapterTwo));
    assert_eq!(
        pages(&h, tm::NAJA_SALAHEEM).last().unwrap(),
        tm::BLACK_COFFIN_NOTE
    );
    for x in [1., -1., 1.] {
        assert!(talk_at(&mut h, x));
    }
    assert_eq!(h.state.aht.completed(), ml::THE_BLACK_COFFIN);
    assert_eq!(
        mission_logs(&h),
        (0..ml::THE_BLACK_COFFIN).collect::<Vec<_>>()
    );
    // Exactly the replayed key items; other lines untouched.
    let mut held = h.state.key_items.aht_urhgan_only();
    assert!(!held.take(KeyItem::JodysAcid));
    assert_eq!(held, tm::expected_keys(ml::THE_BLACK_COFFIN).unwrap());
    assert_eq!(h.state.cop, Default::default());
    assert_eq!(h.state.zilart, Default::default());
    // The stop Continues cold exactly; the r3 shape refuses it unchanged.
    let stop = h.checkpoint();
    assert_eq!(
        cold(&stop, tm::WHITEGATE_SCENE, true).unwrap().checkpoint(),
        stop
    );
    assert!(cold(&stop, tm::WHITEGATE_SCENE, false)
        .err()
        .unwrap()
        .contains("beyond Undersea Scouting"));
}

/// Missions 1 to 14 name their owned events once, in the zone the step is
/// played in (`aht_urhgan_events`): Daswil, Halver, the Ru'Lude palace,
/// Pyopyoroon, and Jazaraat's Headstone on entry and on the win; every
/// other step names none. The record is the line's own.
#[test]
fn aht_urhgan_steps_play_their_owned_events_once() {
    use crate::aht_urhgan_events as ae;
    let seen = |h: &Authority| h.state.sandoria_event.map(|c| (c.zone, c.event, c.serial));
    let here = |h: &Authority| h.state.area.as_ref().unwrap().binding().area_ordinal;
    let mut h = fixture(true);
    let talk = |h: &mut Authority, scene: u64, actor: u32| {
        let step = h.state.aht.completed();
        let before = seen(h).map_or(0, |s| s.2);
        talk_to(h, scene, actor);
        assert_eq!(h.state.aht.completed(), step + 1);
        match ae::completed(step) {
            Some(c) => {
                let (zone, event, serial) = seen(h).unwrap();
                assert_eq!((zone, event), (c.zone, c.event), "{step}");
                assert_eq!(zone, here(h), "{step}: in the speaker's zone");
                assert_eq!(serial, before + 1, "{step}");
            }
            None => assert_eq!(seen(h).map_or(0, |s| s.2), before, "{step}"),
        }
    };
    for step in 0..ml::UNDERSEA_SCOUTING {
        let s = tm::stage(step).unwrap();
        talk(&mut h, s.scene, s.actor);
    }
    talk(&mut h, tm::ALZADAAL_SCENE, tm::UNDERSEA_SPEAKER);
    talk(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    talk(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    hunt(&mut h);
    talk(&mut h, tm::NASHMAU_SCENE, tm::PYOPYOROON);
    assert_eq!(seen(&h).map(|s| (s.0, s.1)), Some((ae::NASHMAU, 279)));
    let serial = seen(&h).unwrap().2;
    assert!(headstone(&mut h));
    assert_eq!(seen(&h), Some((ae::CAEDARVA, 8, serial + 1)));
    assert!(headstone(&mut h), "a second examine opens nothing");
    assert_eq!(seen(&h).unwrap().2, serial + 1);
    fight(&mut h, JAZARAAT);
    assert_eq!(seen(&h), Some((ae::CAEDARVA, 9, serial + 2)));
    talk(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    // The same record as the line's own walk.
    let mut plain = fixture(true);
    to_lost_kingdom(&mut plain);
    place(&mut plain, tm::CAEDARVA_SCENE);
    assert!(headstone(&mut plain));
    fight(&mut plain, JAZARAAT);
    talk_to(&mut plain, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht, plain.state.aht);
    assert_eq!(h.state.key_items, plain.state.key_items);
    assert_eq!(h.state.aht_battlefields, plain.state.aht_battlefields);
}

#[test]
fn jazaraat_lost_by_knockout_and_by_time_then_won() {
    let mut h = fixture(true);
    to_lost_kingdom(&mut h);
    // Knocked out: the battlefield is lost, Jazaraat hides again.
    assert!(headstone(&mut h));
    engage(&mut h, JAZARAAT);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(!h.state.aht_battlefields.won(0));
    assert_eq!(field_logs(&h).last(), Some(&(0, Event::Fell)));
    assert!(!h.state.npc_visible(JAZARAAT));
    assert_eq!(h.state.aht.completed(), ml::LOST_KINGDOM);
    assert!(!h.state.key_items.has(KeyItem::EphramadianGoldCoin));
    rested(&mut h);
    // Out of time: the narrow (BCF4) record with one tick left.
    assert!(headstone(&mut h));
    let mut cp = h.checkpoint();
    let mut bytes = cp.aht_battlefields.encode().unwrap();
    assert_eq!(&bytes[..8], b"FFXIBCF4");
    assert_eq!(bytes[8], 1, "open index 0");
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.aht_battlefields = Ledger::<AhtUrhgan>::decode(&bytes).unwrap();
    h.restore(cp).unwrap();
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert_eq!(field_logs(&h).last(), Some(&(0, Event::TimedOut)));
    assert!(!h.state.npc_visible(JAZARAAT));
    assert_eq!(h.state.aht.completed(), ml::LOST_KINGDOM);
    // A lost record Continues cold exactly; then the third try wins.
    let lost = h.checkpoint();
    assert_eq!(
        cold(&lost, tm::CAEDARVA_SCENE, true).unwrap().checkpoint(),
        lost
    );
    assert!(headstone(&mut h));
    fight(&mut h, JAZARAAT);
    assert_eq!(h.state.aht.completed(), ml::THE_DOLPHIN_CREST);
    assert!(h.state.key_items.has(KeyItem::EphramadianGoldCoin));
}

#[test]
fn chapter_two_steps_cannot_be_taken_out_of_order() {
    let mut h = fixture(true);
    chapter_one(&mut h);
    // At Undersea Scouting: Naja, Pyopyoroon and the Headstone do nothing,
    // and a Great Ameretat drops no acid.
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    talk_to(&mut h, tm::NASHMAU_SCENE, tm::PYOPYOROON);
    assert!(headstone(&mut h));
    assert_eq!(h.state.aht_battlefields.active(), None);
    assert!(!h.state.npc_visible(JAZARAAT));
    hunt(&mut h);
    assert!(!h.state.key_items.has(KeyItem::JodysAcid));
    assert_eq!(h.state.aht.completed(), ml::UNDERSEA_SCOUTING);
    place(&mut h, tm::WHITEGATE_SCENE);
    assert!(pages(&h, tm::NAJA_SALAHEEM)
        .last()
        .unwrap()
        .contains("Alzadaal"));
    // Undersea Scouting, then Astral Waves: the Alzadaal speaker cannot
    // repeat or skip ahead.
    talk_to(&mut h, tm::ALZADAAL_SCENE, tm::UNDERSEA_SPEAKER);
    talk_to(&mut h, tm::ALZADAAL_SCENE, tm::UNDERSEA_SPEAKER);
    assert_eq!(h.state.aht.completed(), ml::ASTRAL_WAVES);
    // Royal Puppeteer due: a second acid is not dropped while one is held,
    // and the Headstone stays shut until Lost Kingdom.
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    hunt(&mut h);
    hunt(&mut h);
    let acids = h
        .state
        .battle
        .entries()
        .iter()
        .filter(|e| matches!(e.kind, crate::battle::Kind::AhtUrhganAcid))
        .count();
    assert_eq!(acids, 1);
    assert!(headstone(&mut h));
    assert_eq!(h.state.aht_battlefields.active(), None);
    // A Lost Kingdom save without the vial (tampered) is refused, and the
    // Headstone would not open for it.
    talk_to(&mut h, tm::NASHMAU_SCENE, tm::PYOPYOROON);
    assert_eq!(h.state.aht.completed(), ml::LOST_KINGDOM);
    let mut bare = h.checkpoint();
    assert!(bare.key_items.take(KeyItem::VialOfSpectralScent));
    assert!(cold(&bare, tm::CAEDARVA_SCENE, true)
        .err()
        .unwrap()
        .contains("disagree"));
    // Jazaraat cannot be engaged before the Headstone opens the fight.
    place(&mut h, tm::CAEDARVA_SCENE);
    h.state.player.position = Vec3::new(0., 0., 8.8);
    assert!(!h.state.npc_visible(JAZARAAT));
    send(&mut h, Command::SelectTarget(Some(JAZARAAT)));
    send(&mut h, Command::Engage);
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    assert_eq!(h.state.aht.completed(), ml::LOST_KINGDOM);
}

#[test]
fn chapter_two_needs_its_capability_and_refuses_its_records_elsewhere() {
    // The r3 shape: the line stops at Undersea Scouting; the Alzadaal
    // speaker, Pyopyoroon and the Headstone are silent bystanders.
    let mut r3 = fixture(false);
    chapter_one(&mut r3);
    talk_to(&mut r3, tm::ALZADAAL_SCENE, tm::UNDERSEA_SPEAKER);
    assert_eq!(r3.state.aht.completed(), ml::UNDERSEA_SCOUTING);
    assert!(headstone(&mut r3));
    assert_eq!(r3.state.aht_battlefields.active(), None);
    assert_eq!(pages(&r3, ch2::HEADSTONE.id), vec!["Hello."]);
    let r3_stop = r3.checkpoint();
    // An r3 stop save Continues exactly in the r4 shape.
    assert_eq!(
        cold(&r3_stop, tm::CAEDARVA_SCENE, true)
            .unwrap()
            .checkpoint(),
        r3_stop
    );
    // The builder needs the 28C capability and is pre-creation only.
    let mut bare = bard_actions::tests::hostile_fixture(75, true, true, true);
    bare.state.toau_available = true;
    bare.state.toau_missions = true;
    assert!(bare.with_toau_chapter_two(true).is_err());
    // r4 saves past the r3 stop, an Astral compass, the acid or an open
    // Jazaraat fight are refused unchanged by r3 and without the policy.
    let mut h = fixture(true);
    to_lost_kingdom(&mut h);
    assert!(headstone(&mut h));
    let open = h.checkpoint();
    for cp in [open.clone()] {
        for (toau, missions, one) in [
            (true, true, true),
            (true, false, false),
            (false, false, false),
        ] {
            let mut refuse = fixture(false);
            refuse.state.toau_available = toau;
            refuse.state.toau_missions = missions;
            refuse.state.toau_chapter_one = one;
            place(&mut refuse, tm::CAEDARVA_SCENE);
            let untouched = refuse.checkpoint();
            assert!(refuse.restore(cp.clone()).is_err());
            assert_eq!(refuse.checkpoint(), untouched);
        }
    }
    // Tampering: the acid at the wrong step, the coin before the win.
    let mut early_acid = r3_stop.clone();
    assert!(early_acid.key_items.grant(KeyItem::JodysAcid));
    assert!(cold(&early_acid, tm::WHITEGATE_SCENE, true)
        .err()
        .unwrap()
        .contains("Jody's acid"));
    let mut early_coin = open.clone();
    early_coin.aht_battlefields = Default::default();
    assert!(early_coin.key_items.grant(KeyItem::EphramadianGoldCoin));
    assert!(cold(&early_coin, tm::CAEDARVA_SCENE, true).is_err());
    let mut won_open = open.clone();
    let mut l = Ledger::<AhtUrhgan>::default();
    assert!(l.enter(0));
    l.resolve(crate::battlefield::Outcome::Won);
    won_open.aht_battlefields = l;
    // The step in progress may hold its win: the mission may ask for more
    // after its fight (`crate::story_beats`).
    assert!(cold(&won_open, tm::CAEDARVA_SCENE, true).is_ok());
    // Progress beyond the r4 stop cannot exist.
    let mut beyond = open;
    // 28E: The Black Coffin is won at the Cutter (index 1).
    let mut both = l;
    assert!(both.enter(1));
    both.resolve(crate::battlefield::Outcome::Won);
    beyond.aht_battlefields = both;
    while beyond.aht.completed() <= ml::THE_BLACK_COFFIN {
        let (mut p, mut k) = (beyond.aht, beyond.key_items);
        if !p.complete(&mut k, &beyond.aht_battlefields).unwrap() {
            k.grant(KeyItem::EphramadianGoldCoin);
            assert!(p.complete(&mut k, &beyond.aht_battlefields).unwrap());
        }
        (beyond.aht, beyond.key_items) = (p, k);
    }
    assert!(cold(&beyond, tm::WHITEGATE_SCENE, true)
        .err()
        .unwrap()
        .contains("beyond The Black Coffin"));
}
