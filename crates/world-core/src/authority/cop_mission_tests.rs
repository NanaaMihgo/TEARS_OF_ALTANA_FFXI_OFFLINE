//! Chains of Promathia 1-1, 1-2, 2-1 and 2-2 through the ordinary Interact
//! command in a catalog WITHOUT the Spires (the 27B `cop-working-r2` shape),
//! where the line stops cleanly at 1-3. Analytical fixtures on the Zilart
//! test pattern: the player stands beside the speakers of Upper Jeuno,
//! Ru'Lude Gardens or Tavnazian Safehold; the policies are set on the created
//! state. Here the 1-3 completion is SEEDED for 2-1/2-2 by recording the three
//! Spire wins and advancing the record through `Track::complete` (labelled
//! where used); `cop_spire_tests` fights them for real, unseeded.
use super::test_walks::walked;
use super::*;
use crate::cop_missions::{
    CHAPTER_TWO_ABSENT_NOTE, DESPACHIAIRE, JUSTINIUS, MONBERAUX, PHERIMOCIEL, RULUDE_AREA,
    RULUDE_SCENE, SAFEHOLD_SCENE, SPIRES_ABSENT_NOTE, UPPER_JEUNO_AREA, UPPER_JEUNO_SCENE,
};
use crate::key_items::KeyItem;

const COUMUNA: u32 = 0x010f404a;
const MAAT: u32 = crate::limit_break::MAAT;

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

fn actor(id: u32, name: &str, x: f32) -> crate::area::Actor {
    crate::area::Actor {
        id,
        source_row: id & 0xfff,
        name: name.into(),
        home: Vec3::new(x, 0., 0.),
        radius: 0.3,
        height: 1.8,
        role: crate::area::Role::Interactable,
    }
}

/// The scene's speaker stands at +2 X and a bystander at -2 X. In Upper
/// Jeuno and Ru'Lude the speaker is a session actor (not in the population),
/// as `with_cop_content` adds it; the bystander is a population actor.
fn place(h: &mut Authority, scene: u64) {
    use crate::area::{Binding, Definition};
    let (ordinal, population, session) = match scene {
        UPPER_JEUNO_SCENE => (
            UPPER_JEUNO_AREA,
            vec![actor(COUMUNA, "Coumuna", -2.)],
            Some((MONBERAUX.id, MONBERAUX.name)),
        ),
        RULUDE_SCENE => (
            RULUDE_AREA,
            vec![actor(MAAT, "Maat", -2.)],
            Some((PHERIMOCIEL.id, PHERIMOCIEL.name)),
        ),
        _ => (
            crate::promathia_zones::TAVNAZIAN_SAFEHOLD.area,
            vec![
                actor(JUSTINIUS, "Justinius", 2.),
                actor(DESPACHIAIRE, "Despachiaire", -2.),
            ],
            None,
        ),
    };
    let binding = Binding {
        scene,
        area_ordinal: ordinal,
        ..h.state.area.as_ref().unwrap().binding()
    };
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
    if let Some((id, name)) = session {
        h.state.npcs.push(Npc {
            id,
            name: name.into(),
            position: Vec3::new(2., 0., 0.),
            pages: Vec::new(),
        });
    }
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
    h.state.area = Some(area);
    h.state.player.position = Vec3::ZERO;
    h.state.conversation.close();
    h.refresh_task_pages();
}

fn fixture(zilart: bool, cop: bool) -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.zilart_available = zilart;
    h.state.cop_available = cop;
    place(&mut h, UPPER_JEUNO_SCENE);
    h
}

/// Stand at `x` (+1 by the speaker, -1 by the bystander), talk, then close.
fn talk_at(h: &mut Authority, x: f32) -> bool {
    h.state.player.position = Vec3::new(x, 0., 0.);
    let opened = send(h, Command::Interact);
    send(h, Command::CloseDialogue);
    opened
}

fn mission_logs(h: &Authority) -> Vec<u8> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::PromathiaMission(step) => Some(step),
            _ => None,
        })
        .collect()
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

/// 1-1 with Monberaux, then 1-2 with Pherimociel.
fn through_one_two() -> Authority {
    walked!("through_one_two", || {
        let mut h = fixture(true, true);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, RULUDE_SCENE);
        assert!(talk_at(&mut h, 1.));
        assert_eq!(h.state.cop.completed(), 2);
        h
    })
}

/// SEEDED 1-3 outcome: the checkpoint (taken in the Safehold) holds the
/// three Spire wins and is advanced past 1-3 through the line's own
/// `complete` (granting the three Lights), as the Spire fights do.
fn seeded_past_mothercrystals(h: &mut Authority) -> Checkpoint {
    place(h, SAFEHOLD_SCENE);
    let mut cp = h.checkpoint();
    assert!(crate::cop_missions::waiting(
        cp.cop,
        crate::cop_missions::Reach::default()
    ));
    let (mut progress, mut keys) = (cp.cop, cp.key_items);
    for i in 0..3 {
        assert!(cp.cop_battlefields.enter(i));
        cp.cop_battlefields
            .resolve(crate::battlefield::Outcome::Won);
    }
    assert!(progress.complete(&mut keys, &cp.cop_battlefields).unwrap());
    cp.cop = progress;
    cp.key_items = keys;
    cp
}

/// A cold restore; a record holding Spire wins needs the Spires.
fn cold(cp: &Checkpoint, scene: u64) -> Authority {
    let mut h = fixture(true, true);
    h.state.cop_spires = cp.cop_battlefields.used();
    place(&mut h, scene);
    h.restore(cp.clone()).unwrap();
    h
}

#[test]
fn promathia_walkthrough_one_one_to_two_two_with_persistence() {
    let mut h = fixture(true, true);
    assert!(h.state.career.campaign().is_some());
    assert!(pages(&h, MONBERAUX.id)[0].contains("Delkfutt"));
    // 1-1: Monberaux grants the amulet once and logs once.
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 1);
    assert!(h.state.key_items.has(KeyItem::MysteriousAmulet));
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
        line.contains("The Rites of Life complete") && line.contains("Mysterious Amulet"),
        "{line}"
    );
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 1);
    assert_eq!(mission_logs(&h), vec![0]);
    // The Zilart line is never read or advanced by this one.
    assert_eq!(h.state.zilart, Default::default());
    // Cold restore mid-line is exact.
    let cp = h.checkpoint();
    assert_eq!(cold(&cp, UPPER_JEUNO_SCENE).checkpoint(), cp);
    // 1-2: Pherimociel, then the line stops at 1-3.
    place(&mut h, RULUDE_SCENE);
    assert!(pages(&h, PHERIMOCIEL.id)[0].contains("Monberaux sent you"));
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 2);
    assert!(pages(&h, PHERIMOCIEL.id)
        .iter()
        .any(|l| l.contains("Memory Flux")));
    assert_eq!(
        pages(&h, PHERIMOCIEL.id).last().unwrap(),
        SPIRES_ABSENT_NOTE,
        "without the Spires Pherimociel names the stop"
    );
    assert!(talk_at(&mut h, 1.));
    assert_eq!(mission_logs(&h), vec![0, 1]);
    assert_eq!(h.state.cop.current().unwrap().name, "The Mothercrystals");
    // At 1-3 without the Spires, Safehold's speakers name the wait and
    // nothing advances.
    place(&mut h, SAFEHOLD_SCENE);
    assert_eq!(pages(&h, JUSTINIUS)[1], SPIRES_ABSENT_NOTE);
    let before = h.checkpoint();
    assert!(talk_at(&mut h, 1.));
    assert!(talk_at(&mut h, -1.));
    assert_eq!(h.state.cop, before.cop);
    assert_eq!(h.state.key_items, before.key_items);
    assert_eq!(mission_logs(&h), vec![0, 1]);
    // 2-1 and 2-2 in the Safehold after the SEEDED 1-3 completion.
    let seeded = seeded_past_mothercrystals(&mut h);
    let mut s = cold(&seeded, SAFEHOLD_SCENE);
    assert_eq!(s.checkpoint(), seeded);
    assert!(pages(&s, JUSTINIUS)[0].contains("light of the Mothercrystals"));
    assert!(talk_at(&mut s, 1.));
    assert_eq!(s.state.cop.completed(), 4);
    assert!(pages(&s, DESPACHIAIRE)[0].contains("Justinius vouches"));
    assert!(talk_at(&mut s, -1.));
    assert_eq!(s.state.cop.completed(), 5);
    // The line stops at 2-3, and Despachiaire says so.
    assert_eq!(s.state.cop.current().unwrap().name, "Distant Beliefs");
    assert!(crate::cop_missions::waiting(
        s.state.cop,
        crate::cop_missions::Reach {
            spires: true,
            chapter_two: false,
            chapter_three: false,
            chapter_four: false,
            chapter_five: false,
            louverance: false,
            three_paths: false,
            chapters_six_seven: false,
            chapter_eight: false,
            dawn: false,
            bibiki: false,
            teleports: false,
            psoxja: false,
            paradox: false,
        }
    ));
    assert_eq!(
        pages(&s, DESPACHIAIRE).last().unwrap(),
        CHAPTER_TWO_ABSENT_NOTE
    );
    assert!(talk_at(&mut s, -1.) && talk_at(&mut s, 1.));
    assert_eq!(s.state.cop.completed(), 5);
    assert_eq!(mission_logs(&s), vec![3, 4]);
    assert_eq!(
        s.state.key_items.held().collect::<Vec<_>>(),
        vec![
            KeyItem::MysteriousAmulet,
            KeyItem::LightOfHolla,
            KeyItem::LightOfDem,
            KeyItem::LightOfMea
        ]
    );
    // Two cold Continues of the finished line are identical and exact.
    let done = s.checkpoint();
    let first = cold(&done, SAFEHOLD_SCENE);
    assert_eq!(first.checkpoint(), done);
    let second = cold(&first.checkpoint(), SAFEHOLD_SCENE);
    assert_eq!(second.checkpoint(), done);
}

#[test]
fn promathia_steps_cannot_be_skipped_or_spoken_elsewhere() {
    // Pherimociel before Monberaux: she speaks, nothing advances.
    let mut h = fixture(true, true);
    place(&mut h, RULUDE_SCENE);
    assert_eq!(
        pages(&h, PHERIMOCIEL.id),
        vec!["Pherimociel is not expecting you."]
    );
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 0);
    // The bystanders (Maat, Coumuna) never advance the line.
    assert!(talk_at(&mut h, -1.));
    place(&mut h, UPPER_JEUNO_SCENE);
    assert!(talk_at(&mut h, -1.));
    assert_eq!(h.state.cop.completed(), 0);
    // Monberaux's identity in a foreign scene is not Monberaux of Upper Jeuno.
    place(&mut h, RULUDE_SCENE);
    h.state.npcs.iter_mut().for_each(|n| {
        if n.id == PHERIMOCIEL.id {
            n.id = MONBERAUX.id;
            n.pages = vec!["Hello.".into()];
        }
    });
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 0);
    assert!(!h.state.key_items.used());
    // Safehold residents before 2-1 is due: nothing.
    place(&mut h, SAFEHOLD_SCENE);
    assert!(pages(&h, JUSTINIUS)[0].contains("bars the way"));
    assert!(talk_at(&mut h, 1.) && talk_at(&mut h, -1.));
    assert_eq!(h.state.cop.completed(), 0);
    assert!(mission_logs(&h).is_empty());
    // Despachiaire before Justinius, even past the SEEDED 1-3.
    let mut h = through_one_two();
    let mut s = cold(&seeded_past_mothercrystals(&mut h), SAFEHOLD_SCENE);
    assert!(talk_at(&mut s, -1.));
    assert_eq!(s.state.cop.completed(), 3);
    assert!(mission_logs(&s).is_empty());
}

#[test]
fn promathia_missing_key_items_refuse_atomically() {
    let mut h = fixture(true, true);
    assert!(talk_at(&mut h, 1.));
    assert!(h.state.key_items.take(KeyItem::MysteriousAmulet));
    place(&mut h, RULUDE_SCENE);
    assert!(pages(&h, PHERIMOCIEL.id)[0].contains("key item is missing"));
    let before = (h.state.cop, h.state.key_items);
    assert!(talk_at(&mut h, 1.));
    assert_eq!((h.state.cop, h.state.key_items), before);
    // Past the SEEDED 1-3 without one Light, Justinius refuses too.
    let mut h = through_one_two();
    let mut cp = seeded_past_mothercrystals(&mut h);
    assert!(cp.key_items.take(KeyItem::LightOfDem));
    let mut s = cold(&cp, SAFEHOLD_SCENE);
    assert!(talk_at(&mut s, 1.));
    assert_eq!(s.state.cop.completed(), 3);
    assert!(mission_logs(&s).is_empty());
}

#[test]
fn promathia_requires_its_policy_and_the_zilart_policy() {
    // Policy off: speakers are silent bystanders and nothing advances.
    let mut off = fixture(true, false);
    assert!(pages(&off, MONBERAUX.id).is_empty());
    off.state
        .npcs
        .iter_mut()
        .for_each(|n| n.pages = vec!["Hello.".into()]);
    assert!(talk_at(&mut off, 1.));
    assert_eq!(off.state.cop, Default::default());
    assert!(!off.state.key_items.used());
    // Without the Zilart policy the character is not eligible.
    let mut no_zilart = fixture(false, true);
    assert!(pages(&no_zilart, MONBERAUX.id)[0].contains("sworn adventurer"));
    assert!(talk_at(&mut no_zilart, 1.));
    assert_eq!(no_zilart.state.cop.completed(), 0);
    // The builder is pre-creation only.
    assert!(fixture(true, false).with_cop_content(true).is_err());
}

#[test]
fn promathia_saves_require_the_policy_and_restore_unchanged_otherwise() {
    let h = through_one_two();
    let cp = h.checkpoint();
    assert!(cp.cop.used());
    for (zilart, cop) in [(true, false), (false, false)] {
        let mut refuse = fixture(zilart, cop);
        place(&mut refuse, RULUDE_SCENE);
        let untouched = refuse.checkpoint();
        let err = refuse.restore(cp.clone()).unwrap_err();
        assert!(err.contains("policy"), "{err}");
        assert_eq!(refuse.checkpoint(), untouched);
    }
    // A Promathia key item alone also needs the policy.
    let mut keys_only = fixture(true, false).checkpoint();
    assert!(keys_only.key_items.grant(KeyItem::MysteriousAmulet));
    let mut refuse = fixture(true, false);
    assert!(refuse
        .restore(keys_only.clone())
        .unwrap_err()
        .contains("Chains of Promathia policy"));
    // ...but a Zilart-only save is untouched by the Promathia policy.
    let mut zilart_only = fixture(true, false).checkpoint();
    assert!(zilart_only.key_items.grant(KeyItem::MapOfNorg));
    let mut ok = fixture(true, false);
    ok.restore(zilart_only.clone()).unwrap();
    assert_eq!(ok.checkpoint(), zilart_only);
    // A save without any Promathia record restores identically either way.
    let plain = fixture(true, false).checkpoint();
    assert!(!plain.cop.used() && !plain.cop_battlefields.used());
    let mut with = fixture(true, true);
    with.restore(plain.clone()).unwrap();
    assert_eq!(with.checkpoint(), plain);
    // A win past the 27 battlefields of this build (the 27Q table ends at
    // Dawn's Empyreal Paradox fight, index 26) names a battlefield it does
    // not have; only the wide (BCF3) layout can express one.
    let mut raw = [0u8; crate::battlefield::RECORD_SIZE];
    raw[..8].copy_from_slice(b"FFXIBCF3");
    raw[8..12].copy_from_slice(&(1u32 << 27).to_le_bytes());
    assert!(crate::battlefield::Ledger::<crate::mission_line::Promathia>::decode(&raw).is_err());
}

#[test]
fn session_speakers_join_upper_jeuno_and_rulude_on_supported_floor_only() {
    use crate::area::{Binding, Definition};
    use crate::collision::CollisionWorld;
    let plane = |cx: f32, y: f32, cz: f32| {
        CollisionWorld::new([
            [
                [cx - 30., y, cz - 30.],
                [cx + 30., y, cz + 30.],
                [cx + 30., y, cz - 30.],
            ],
            [
                [cx - 30., y, cz - 30.],
                [cx - 30., y, cz + 30.],
                [cx + 30., y, cz + 30.],
            ],
        ])
    };
    let build = |scene: u64, area_ordinal: u16, world: CollisionWorld, spawn: Vec3| {
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal,
                    entity_slot: 6720 + u32::from(area_ordinal),
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                spawn,
            )
            .unwrap(),
        );
        Authority::new_area(world, spawn.xz(), scene, area)
            .unwrap()
            .with_character_storage()
            .unwrap()
    };
    let jeuno = || {
        build(
            UPPER_JEUNO_SCENE,
            UPPER_JEUNO_AREA,
            plane(-90., 0., 171.),
            Vec3::new(-100., 0., 180.),
        )
    };
    // Off: no speaker. On without Zilart: refused.
    let off = jeuno().with_zilart_content(true).unwrap();
    assert!(off.state.npcs.iter().all(|n| n.id != MONBERAUX.id));
    assert!(jeuno().with_cop_content(true).is_err());
    let on = jeuno()
        .with_zilart_content(true)
        .unwrap()
        .with_cop_content(true)
        .unwrap();
    let m = on.state.npcs.iter().find(|n| n.id == MONBERAUX.id).unwrap();
    assert_eq!((m.name.as_str(), m.position), ("Monberaux", MONBERAUX.home));
    assert!(on.state.npcs.iter().all(|n| n.id != PHERIMOCIEL.id));
    // The population identity is unchanged by the session speaker.
    assert_eq!(
        on.state.area.as_ref().unwrap().identity(),
        off.state.area.as_ref().unwrap().identity()
    );
    // Ru'Lude: re-grounded within 0.6 m; a floor too far away refuses.
    let rulude = |y: f32| {
        build(
            RULUDE_SCENE,
            RULUDE_AREA,
            plane(-23., y, -50.),
            Vec3::new(-30., y, -45.),
        )
        .with_zilart_content(true)
        .unwrap()
        .with_cop_content(true)
    };
    let p = rulude(-9.).unwrap();
    let n = p
        .state
        .npcs
        .iter()
        .find(|n| n.id == PHERIMOCIEL.id)
        .unwrap();
    assert_eq!(n.position, Vec3::new(-23., -9., -50.));
    assert!(rulude(-5.).err().unwrap().contains("Pherimociel"));
    // Another area gets neither speaker.
    let other = build(
        RULUDE_SCENE ^ 1,
        RULUDE_AREA,
        plane(-23., -9., -50.),
        Vec3::new(-30., -9., -45.),
    )
    .with_zilart_content(true)
    .unwrap()
    .with_cop_content(true)
    .unwrap();
    assert!(other
        .state
        .npcs
        .iter()
        .all(|n| n.id != PHERIMOCIEL.id && n.id != MONBERAUX.id));
}
