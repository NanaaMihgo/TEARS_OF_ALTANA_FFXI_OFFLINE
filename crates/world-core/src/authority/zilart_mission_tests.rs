//! Rise of the Zilart missions 1-3 through the ordinary Interact command.
//! Analytical fixtures: the player stands in Norg or Kazham beside the
//! admitted residents; the Zilart policy is enabled on the restored state.
use super::test_walks::walked;
use super::*;
use crate::key_items::KeyItem;
use crate::zilart_missions::{GILGAMESH, KAZHAM_RESIDENT, KAZHAM_SCENE, MUZAFFAR};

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

/// Muzaffar stands at +2 X and Gilgamesh at -2 X; Kazham holds its one resident.
fn place(h: &mut Authority, scene: u64, ordinal: u16) {
    use crate::area::{Binding, Definition};
    let binding = Binding {
        scene,
        area_ordinal: ordinal,
        ..h.state.area.as_ref().unwrap().binding()
    };
    let actors = if scene == crate::landscapes::NORG_SCENE {
        vec![
            actor(MUZAFFAR, "Muzaffar", 2.),
            actor(GILGAMESH, "Gilgamesh", -2.),
        ]
    } else {
        vec![actor(KAZHAM_RESIDENT, "Dheo Nbolo", 2.)]
    };
    let area =
        std::sync::Arc::new(Definition::new_with_spawn(binding, actors, Vec3::ZERO).unwrap());
    h.state.npcs = area
        .actors()
        .iter()
        .map(|a| Npc {
            id: a.id,
            name: a.name.clone(),
            position: a.home,
            pages: Vec::new(),
        })
        .collect();
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
    h.state.area = Some(area);
    h.state.player.position = Vec3::ZERO;
    h.state.conversation.close();
    h.refresh_task_pages();
}

fn fixture(zilart: bool) -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.zilart_available = zilart;
    place(
        &mut h,
        crate::landscapes::NORG_SCENE,
        crate::landscapes::NORG,
    );
    h
}

/// Stand at `x` (+1 beside Muzaffar or Kazham's resident, -1 by Gilgamesh), talk,
/// then close the dialogue. Returns whether a conversation opened.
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
            crate::battle::Kind::ZilartMission(step) => Some(step),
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

/// Missions 1 and 2 in Norg, then mission 3 in Kazham.
fn through_three() -> Authority {
    walked!("through_three", || {
        let mut h = fixture(true);
        assert!(talk_at(&mut h, 1.));
        assert!(talk_at(&mut h, -1.));
        place(&mut h, KAZHAM_SCENE, 250);
        assert!(talk_at(&mut h, 1.));
        h
    })
}

#[test]
fn zilart_missions_one_to_three_progress_and_grant_key_items_once() {
    let mut h = fixture(true);
    assert!(h.state.career.campaign().is_some());
    assert_eq!(h.state.zilart.completed(), 0);
    assert!(pages(&h, MUZAFFAR)[0].contains("landlubber"));
    // Mission 1: Muzaffar on Norg's dock.
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.zilart.completed(), 1);
    assert!(h.state.key_items.has(KeyItem::MapOfNorg));
    assert_eq!(
        pages(&h, MUZAFFAR).last().unwrap(),
        "Key item obtained: Map of Norg."
    );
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
        line.contains("The New Frontier complete") && line.contains("Map of Norg"),
        "{line}"
    );
    // Talking again repeats the text but neither re-grants nor re-advances.
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.zilart.completed(), 1);
    assert_eq!(mission_logs(&h), vec![0]);
    // Mission 2: Gilgamesh.
    assert!(talk_at(&mut h, -1.));
    assert_eq!(h.state.zilart.completed(), 2);
    assert!(h.state.key_items.has(KeyItem::MapOfNorg));
    assert!(pages(&h, GILGAMESH)[2].contains("Kazham"));
    assert!(talk_at(&mut h, -1.));
    assert_eq!(mission_logs(&h), vec![0, 1]);
    // Mission 3: Kazham's resident carries the chieftainess's key.
    place(&mut h, KAZHAM_SCENE, 250);
    assert!(pages(&h, KAZHAM_RESIDENT)[0].contains("chieftainess"));
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.zilart.completed(), 3);
    assert!(h.state.key_items.has(KeyItem::SacrificialChamberKey));
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.zilart.completed(), 3);
    assert_eq!(mission_logs(&h), vec![0, 1, 2]);
    assert_eq!(
        h.state.key_items.held().collect::<Vec<_>>(),
        vec![KeyItem::MapOfNorg, KeyItem::SacrificialChamberKey]
    );
    // Mission 4 is not a text stage: nothing further advances here.
    assert_eq!(
        h.state.zilart.current().unwrap().name,
        "The Temple of Uggalepih"
    );
}

#[test]
fn zilart_wrong_resident_or_scene_is_refused() {
    // Kazham's resident cannot start the line.
    let mut h = fixture(true);
    place(&mut h, KAZHAM_SCENE, 250);
    talk_at(&mut h, 1.);
    assert_eq!(h.state.zilart.completed(), 0);
    // Muzaffar's identity in a foreign scene is not Muzaffar of Norg.
    let mut foreign = fixture(true);
    let binding = foreign.state.area.as_ref().unwrap().binding();
    let moved = crate::area::Definition::new_with_spawn(
        crate::area::Binding {
            scene: KAZHAM_SCENE,
            area_ordinal: 250,
            ..binding
        },
        vec![actor(MUZAFFAR, "Muzaffar", 2.)],
        Vec3::ZERO,
    )
    .unwrap();
    foreign.state.area = Some(std::sync::Arc::new(moved));
    foreign.state.npcs.retain(|n| n.id == MUZAFFAR);
    foreign.state.npcs[0].pages = vec!["Hello".into()];
    assert!(talk_at(&mut foreign, 1.));
    assert_eq!(foreign.state.zilart.completed(), 0);
    assert!(!foreign.state.key_items.used());
    assert!(mission_logs(&foreign).is_empty());
}

#[test]
fn zilart_steps_cannot_be_skipped() {
    let mut h = fixture(true);
    // Gilgamesh before Muzaffar: he speaks, nothing advances.
    assert!(pages(&h, GILGAMESH)[0].contains("vouch"));
    assert!(talk_at(&mut h, -1.));
    assert_eq!(h.state.zilart.completed(), 0);
    // Kazham before Gilgamesh: the resident has no mission text yet.
    assert!(talk_at(&mut h, 1.));
    place(&mut h, KAZHAM_SCENE, 250);
    assert!(pages(&h, KAZHAM_RESIDENT).is_empty());
    talk_at(&mut h, 1.);
    assert_eq!(h.state.zilart.completed(), 1);
    assert!(!h.state.key_items.has(KeyItem::SacrificialChamberKey));
    // Without the Map of Norg, Gilgamesh's step stays blocked atomically.
    place(
        &mut h,
        crate::landscapes::NORG_SCENE,
        crate::landscapes::NORG,
    );
    assert!(h.state.key_items.take(KeyItem::MapOfNorg));
    talk_at(&mut h, -1.);
    assert_eq!(h.state.zilart.completed(), 1);
    assert_eq!(mission_logs(&h), vec![0]);
}

#[test]
fn zilart_missions_require_policy_and_eligibility() {
    let mut off = fixture(false);
    assert!(pages(&off, MUZAFFAR).is_empty());
    off.state.npcs[0].pages = vec!["Hello".into()];
    assert!(talk_at(&mut off, 1.));
    assert_eq!(off.state.zilart.completed(), 0);
    assert!(!off.state.key_items.used());
    // The builder is a pre-creation capability only.
    let created = fixture(false);
    assert!(created.with_zilart_content(true).is_err());
}

#[test]
fn zilart_progress_restores_cold_and_exact_and_requires_policy() {
    let h = through_three();
    let cp = h.checkpoint();
    assert_eq!(cp.zilart.completed(), 3);
    assert!(cp.key_items.has(KeyItem::SacrificialChamberKey));
    let mut cold = fixture(true);
    place(&mut cold, KAZHAM_SCENE, 250);
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    // The restored line does not re-grant on a repeat talk.
    assert!(talk_at(&mut cold, 1.));
    assert_eq!(cold.state.zilart, cp.zilart);
    assert_eq!(cold.state.key_items, cp.key_items);
    // A catalog without the policy refuses the save unchanged.
    let mut refuse = fixture(false);
    place(&mut refuse, KAZHAM_SCENE, 250);
    let untouched = refuse.checkpoint();
    assert!(refuse
        .restore(cp)
        .unwrap_err()
        .contains("requires the Zilart policy"));
    assert_eq!(refuse.checkpoint(), untouched);
}
