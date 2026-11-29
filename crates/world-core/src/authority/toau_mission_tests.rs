//! Treasures of Aht Urhgan missions 1 to 4 through the ordinary Interact
//! command in the 28B `toau-working-r2` shape, where the line stops cleanly
//! at Immortal Sentries. Analytical fixtures on the Promathia test pattern:
//! the player stands beside Whitegate's mission residents (Naja Salaheem at
//! +2 X, Raillefal at -2 X); the capabilities are set on the created state.
//! Nothing is seeded on the walk to the stop; the tamper and restore cases
//! build records only through the line's own `Track::complete`.
use super::*;
use crate::key_items::KeyItem;
use crate::toau_missions::{NAJA_SALAHEEM, RAILLEFAL, UNAVAILABLE_NOTE, WHITEGATE_SCENE};

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

fn actor(id: u32, row: u32, name: &str, x: f32) -> crate::area::Actor {
    crate::area::Actor {
        id,
        source_row: row,
        name: name.into(),
        home: Vec3::new(x, 0., 0.),
        radius: 0.3,
        height: 1.8,
        role: crate::area::Role::Interactable,
    }
}

/// Whitegate (or, for `scene` Al Zahbi, the same two identities there).
fn place(h: &mut Authority, scene: u64) {
    use crate::area::{Binding, Definition};
    let ordinal = crate::aht_urhgan_zones::zone_by_scene(scene).unwrap().area;
    let binding = Binding {
        scene,
        area_ordinal: ordinal,
        ..h.state.area.as_ref().unwrap().binding()
    };
    let population = vec![
        actor(NAJA_SALAHEEM, 129, "Naja Salaheem", 2.),
        actor(RAILLEFAL, 194, "Raillefal", -2.),
    ];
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
    h.state.player.position = Vec3::ZERO;
    h.state.conversation.close();
    h.refresh_task_pages();
}

fn fixture(toau: bool, missions: bool) -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.toau_available = toau;
    h.state.toau_missions = missions;
    place(&mut h, WHITEGATE_SCENE);
    h
}

/// Stand at `x` (+1 by Naja, -1 by Raillefal), talk, then close.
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
            crate::battle::Kind::AhtUrhganMission(step) => Some(step),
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

fn cold(cp: &Checkpoint) -> Authority {
    let mut h = fixture(true, true);
    h.restore(cp.clone()).unwrap();
    h
}

/// A checkpoint advanced to `completed` through the line's own completion
/// (only for refusal cases: beyond the stop is not reachable in 28B).
fn advanced(completed: u8) -> Checkpoint {
    let mut cp = fixture(true, true).checkpoint();
    while cp.aht.completed() < completed {
        let (mut p, mut k) = (cp.aht, cp.key_items);
        assert!(p.complete(&mut k, &cp.aht_battlefields).unwrap());
        (cp.aht, cp.key_items) = (p, k);
    }
    cp
}

#[test]
fn aht_urhgan_walk_from_land_of_sacred_serpents_to_the_immortal_sentries_stop() {
    let mut h = fixture(true, true);
    assert!(h.state.career.campaign().is_some());
    assert!(pages(&h, NAJA_SALAHEEM)[0].contains("Mhaura boat"));
    assert_eq!(
        pages(&h, RAILLEFAL),
        vec!["Raillefal stares out toward the harbour and says nothing."]
    );
    // Mission 1: Naja signs the player on and hands over the package, once.
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.aht.completed(), 1);
    assert!(h.state.key_items.has(KeyItem::SuppliesPackage));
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
        line.contains("Land of Sacred Serpents complete") && line.contains("Supplies Package"),
        "{line}"
    );
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.aht.completed(), 1);
    assert_eq!(mission_logs(&h), vec![0]);
    // The stop: mission 2 is current and unavailable; both speakers say so
    // and nothing advances or is granted.
    assert_eq!(h.state.aht.current().unwrap().name, "Immortal Sentries");
    assert!(crate::toau_missions::waiting(h.state.aht, false));
    assert_eq!(pages(&h, NAJA_SALAHEEM).last().unwrap(), UNAVAILABLE_NOTE);
    assert_eq!(pages(&h, RAILLEFAL)[1], UNAVAILABLE_NOTE);
    let before = h.checkpoint();
    for x in [1., -1., 1.] {
        assert!(talk_at(&mut h, x));
    }
    assert_eq!(h.state.aht, before.aht);
    assert_eq!(h.state.key_items, before.key_items);
    assert_eq!(mission_logs(&h), vec![0]);
    // Other lines are never read or advanced by this one.
    assert_eq!(h.state.cop, Default::default());
    assert_eq!(h.state.zilart, Default::default());
    assert!(!h.state.aht_battlefields.used());
    // Two cold Continues of the stop are identical and exact.
    let stop = h.checkpoint();
    let first = cold(&stop);
    assert_eq!(first.checkpoint(), stop);
    assert_eq!(cold(&first.checkpoint()).checkpoint(), stop);
    assert_eq!(
        pages(&first, NAJA_SALAHEEM).last().unwrap(),
        UNAVAILABLE_NOTE
    );
}

#[test]
fn aht_urhgan_steps_cannot_be_skipped_or_spoken_elsewhere() {
    // Raillefal before Naja: he speaks, nothing advances.
    let mut h = fixture(true, true);
    assert!(talk_at(&mut h, -1.));
    assert_eq!(h.state.aht.completed(), 0);
    assert!(!h.state.key_items.used());
    // Naja's identity in Al Zahbi is not Whitegate's Naja.
    place(&mut h, crate::aht_urhgan_zones::AL_ZAHBI.scene);
    assert_eq!(pages(&h, NAJA_SALAHEEM), vec!["Hello."]);
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.aht.completed(), 0);
    assert!(mission_logs(&h).is_empty());
    // A character without a nation campaign: `toau_mission_host_tests`.
}

#[test]
fn aht_urhgan_missions_need_their_capability_and_toau_rules() {
    // Capability off (the toau-working-r1 shape, or no policy): the
    // residents are silent bystanders and nothing advances.
    for (toau, missions) in [(true, false), (false, false)] {
        let mut off = fixture(toau, missions);
        assert_eq!(pages(&off, NAJA_SALAHEEM), vec!["Hello."]);
        assert!(talk_at(&mut off, 1.));
        assert_eq!(off.state.aht, Default::default());
        assert!(!off.state.key_items.used());
        assert!(mission_logs(&off).is_empty());
    }
    // The builder needs toau.rules and is pre-creation only.
    assert!(fixture(true, false).with_toau_missions(true).is_err());
}

#[test]
fn aht_urhgan_saves_need_the_capability_and_restore_unchanged_otherwise() {
    let mut h = fixture(true, true);
    assert!(talk_at(&mut h, 1.));
    let cp = h.checkpoint();
    assert!(cp.aht.used());
    for (toau, missions) in [(true, false), (false, false)] {
        let mut refuse = fixture(toau, missions);
        let untouched = refuse.checkpoint();
        let err = refuse.restore(cp.clone()).unwrap_err();
        assert!(err.contains("Treasures of Aht Urhgan missions"), "{err}");
        assert_eq!(refuse.checkpoint(), untouched);
    }
    // An Aht Urhgan key item alone also needs the capability.
    let mut keys_only = fixture(true, false).checkpoint();
    assert!(keys_only.key_items.grant(KeyItem::SuppliesPackage));
    let mut refuse = fixture(true, false);
    assert!(refuse
        .restore(keys_only)
        .unwrap_err()
        .contains("Treasures of Aht Urhgan"));
    // A save without any Aht Urhgan record restores identically either way,
    // and a Zilart key item never needs the Aht Urhgan capability.
    let plain = fixture(false, false).checkpoint();
    assert!(!plain.aht.used() && !plain.aht_battlefields.used());
    let mut with = fixture(true, true);
    with.restore(plain.clone()).unwrap();
    assert_eq!(with.checkpoint(), plain);
    let mut zilart = fixture(true, true);
    zilart.state.zilart_available = true;
    let mut zk = zilart.checkpoint();
    assert!(zk.key_items.grant(KeyItem::MapOfNorg));
    zilart.restore(zk.clone()).unwrap();
    assert_eq!(zilart.checkpoint(), zk);
    // The Aht Urhgan key item is not a Zilart one: with the missions on and
    // the Zilart policy off, mission 1's save still restores.
    assert!(!fixture(true, true).state.zilart_available);
    assert_eq!(cold(&cp).checkpoint(), cp);
}

#[test]
fn tampered_aht_urhgan_records_are_refused_unchanged() {
    let stop = advanced(1);
    assert_eq!(cold(&stop).checkpoint(), stop);
    let refused = |cp: Checkpoint, why: &str| {
        let mut h = fixture(true, true);
        let untouched = h.checkpoint();
        let err = h.restore(cp).unwrap_err();
        assert!(err.contains(why), "{err}");
        assert_eq!(h.checkpoint(), untouched);
    };
    // The package taken away, or a badge or letter not yet earned.
    let mut lost = stop.clone();
    assert!(lost.key_items.take(KeyItem::SuppliesPackage));
    refused(lost, "disagree");
    for k in [KeyItem::PscWildcatBadge, KeyItem::RaillefalsLetter] {
        let mut extra = stop.clone();
        assert!(extra.key_items.grant(k));
        refused(extra, "disagree");
    }
    // A package before mission 1.
    let mut early = fixture(true, true).checkpoint();
    assert!(early.key_items.grant(KeyItem::SuppliesPackage));
    refused(early, "disagree");
    // Progress past the stop needs a Staging Point (28C), even with exactly
    // the key items its steps grant.
    for completed in [2, 3, 4] {
        refused(advanced(completed), "Staging Point");
    }
    // A BCF4 record beyond the 28D to 28H battlefields cannot exist, and
    // Lost Kingdom's (index 0) open at the stop is refused.
    let mut raw = [0u8; crate::battlefield::RECORD_SIZE];
    raw[..8].copy_from_slice(b"FFXIBCF4");
    raw[8] = 9;
    raw[9] = 1;
    assert!(crate::battlefield::Ledger::<crate::mission_line::AhtUrhgan>::decode(&raw).is_err());
    raw[8] = 1;
    let mut open = stop.clone();
    open.aht_battlefields =
        crate::battlefield::Ledger::<crate::mission_line::AhtUrhgan>::decode(&raw).unwrap();
    let mut h = fixture(true, true);
    let untouched = h.checkpoint();
    assert!(h.restore(open).is_err());
    assert_eq!(h.checkpoint(), untouched);
}
