//! Treasures of Aht Urhgan 28I (the `toau-working-r10` shape: the exact
//! `toau-finale.rules` policy beside a 28H catalog) through the ordinary
//! Interact, combat and ring-choice commands with no seeded completion: the
//! line from mission 1 to the finished line, every fight of the line fought
//! (the 28H walk), then Ragnarok at Naja Salaheem, Imperial Coronation at the
//! Imperial Whitegate, The Empress Crowned by choosing a ring there and
//! Eternal Mercenary at Naja. Also each ring as the choice (exactly one,
//! never twice), wrong order, the full bag, the r9 shape, earlier shapes and
//! policy-off refusals, tampered rewards and cold Continues at every finale
//! step and at the finished line.
//!
//! Analytical fixtures on the 28H pattern (`toau_chapter_six_tests`).
use super::test_walks::walked;
use super::toau_chapter_six_tests as six;
use super::*;
use crate::inventory::Item;
use crate::key_items::KeyItem;
use crate::mission_line::{self as ml, AhtUrhgan};
use crate::toau_missions as tm;

/// The r10 shape (`finale`), or the r9 (28H) shape.
fn fixture(finale: bool) -> Authority {
    let mut h = six::fixture(true);
    h.state.toau_finale = finale;
    h.refresh_task_pages();
    h
}
/// A fresh [`fixture`] (`finale`) walked to Ragnarok, once per test process
/// (see `test_walks`).
fn at_ragnarok(finale: bool) -> Authority {
    walked!("at_ragnarok", finale, || {
        let mut h = fixture(finale);
        six::to_step(&mut h, ml::RAGNAROK);
        h
    })
}
fn gate_spot() -> Vec3 {
    let i = six::speakers(tm::WHITEGATE_SCENE)
        .iter()
        .position(|(id, ..)| *id == tm::IMPERIAL_WHITEGATE)
        .unwrap();
    six::SPOTS[i].1
}
/// Open the Imperial Whitegate's dialogue and leave it open.
fn open_gate(h: &mut Authority) -> bool {
    six::place(h, tm::WHITEGATE_SCENE);
    h.state.player.position = gate_spot();
    six::send(h, Command::Interact)
}
fn choose(h: &mut Authority, ring: Item) -> bool {
    six::send(h, Command::ChooseAhtUrhganRing(ring))
}
fn held(h: &Authority, item: Item) -> u16 {
    h.state.inventory.count(item) + h.state.storage.count(item)
}
fn rings(h: &Authority) -> Vec<u16> {
    tm::RINGS.iter().map(|r| held(h, *r)).collect()
}
fn item_logs(h: &Authority) -> Vec<Item> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::AhtUrhganItem(item) => Some(item),
            _ => None,
        })
        .collect()
}
fn cold(cp: &Checkpoint, scene: u64, finale: bool) -> Result<Authority, String> {
    let mut h = fixture(finale);
    six::place(&mut h, scene);
    h.restore(cp.clone())?;
    Ok(h)
}
/// Cold Continue twice, exactly, in the r10 shape.
fn continues_exactly(cp: &Checkpoint, scene: u64) {
    let once = cold(cp, scene, true).unwrap();
    assert_eq!(once.checkpoint(), *cp);
    assert_eq!(
        cold(&once.checkpoint(), scene, true).unwrap().checkpoint(),
        *cp
    );
}
/// The 28H walk to Ragnarok, then the finale up to `target` (at most
/// Eternal Mercenary done), choosing `ring` at The Empress Crowned.
fn to_step(h: &mut Authority, target: u8, ring: Item) {
    if h.state.aht.completed() < ml::RAGNAROK {
        six::to_step(h, ml::RAGNAROK.min(target));
    }
    while h.state.aht.completed() < target {
        let step = h.state.aht.completed();
        match step {
            ml::RAGNAROK | ml::ETERNAL_MERCENARY => {
                six::talk_to(h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM)
            }
            ml::IMPERIAL_CORONATION => six::talk_to(h, tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE),
            ml::THE_EMPRESS_CROWNED => {
                assert!(open_gate(h));
                assert!(choose(h, ring));
                six::send(h, Command::CloseDialogue);
            }
            _ => unreachable!(),
        }
        assert_eq!(h.state.aht.completed(), step + 1, "{step}");
    }
}

#[test]
fn aht_urhgan_walk_from_mission_one_to_the_finished_line() {
    let mut h = at_ragnarok(true);
    assert_eq!(h.state.aht.completed(), ml::RAGNAROK);
    // Nyzul Isle's mark points home instead of naming the 28H wait.
    six::place(&mut h, tm::NYZUL_SCENE);
    let mark = six::pages(&h, tm::NYZUL_MARK);
    assert_eq!(mark.last().unwrap(), tm::RAGNAROK_HINT);
    assert!(!mark.iter().any(|l| l == tm::RAGNAROK_NOTE));
    // 45 Ragnarok at Naja: offered, then complete.
    six::place(&mut h, tm::WHITEGATE_SCENE);
    assert_eq!(
        six::pages(&h, tm::NAJA_SALAHEEM),
        vec![tm::stage(ml::RAGNAROK).unwrap().prompt]
    );
    six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::IMPERIAL_CORONATION);
    assert_eq!(
        six::pages(&h, tm::NAJA_SALAHEEM),
        tm::stage(ml::RAGNAROK).unwrap().dialogue.to_vec()
    );
    // 46 Imperial Coronation at the Imperial Whitegate; its text ends with
    // the ring choice, which stays offered until made.
    assert_eq!(
        six::pages(&h, tm::IMPERIAL_WHITEGATE),
        vec![tm::stage(ml::IMPERIAL_CORONATION).unwrap().prompt]
    );
    six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE);
    assert_eq!(h.state.aht.completed(), ml::THE_EMPRESS_CROWNED);
    assert_eq!(
        six::pages(&h, tm::IMPERIAL_WHITEGATE).last().unwrap(),
        tm::RING_CHOICE
    );
    // Talking again completes nothing; the choice is not a talk.
    six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE);
    six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::THE_EMPRESS_CROWNED);
    assert_eq!(rings(&h), [0, 0, 0]);
    assert_eq!(held(&h, tm::STANDARD), 0);
    // 47 The Empress Crowned: the gate's dialogue open, Ulthalam's Ring.
    assert!(open_gate(&mut h));
    assert!(h.state.aht_ring_dialogue());
    assert_eq!(h.state.aht_ring_blocker(tm::RINGS[1]), None);
    assert!(choose(&mut h, tm::RINGS[1]));
    six::send(&mut h, Command::CloseDialogue);
    assert_eq!(h.state.aht.completed(), ml::ETERNAL_MERCENARY);
    assert_eq!(rings(&h), [0, 1, 0]);
    assert_eq!(h.state.inventory.count(tm::STANDARD), 1);
    assert_eq!(item_logs(&h), vec![tm::STANDARD, tm::RINGS[1]]);
    // 48 Eternal Mercenary at Naja: the Glory Crown, and the line is done.
    six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert!(h.state.aht.finished());
    assert_eq!(usize::from(h.state.aht.completed()), ml::AHT_URHGAN.len());
    assert_eq!(h.state.inventory.count(tm::CROWN), 1);
    assert_eq!(item_logs(&h), vec![tm::STANDARD, tm::RINGS[1], tm::CROWN]);
    assert!(tm::status(h.state.aht, tm::Shape::Finale).contains(tm::COMPLETE_NOTE));
    assert!(!tm::waiting(h.state.aht, tm::Shape::Finale));
    let naja = six::pages(&h, tm::NAJA_SALAHEEM);
    assert_eq!(naja.last().unwrap(), tm::COMPLETE_NOTE);
    // Every mission logged once, in order, ending with the finale.
    let logs = six::mission_logs(&h);
    let first = ml::AHT_URHGAN.len() as u8 - logs.len() as u8;
    assert_eq!(
        logs,
        (first..ml::AHT_URHGAN.len() as u8).collect::<Vec<_>>()
    );
    assert!(logs.ends_with(&[
        ml::RAGNAROK,
        ml::IMPERIAL_CORONATION,
        ml::THE_EMPRESS_CROWNED,
        ml::ETERNAL_MERCENARY
    ]));
    // The finished line holds the mirror (the 28H key items), every fight
    // won and nothing more; talking changes nothing.
    assert_eq!(
        h.state.key_items.aht_urhgan_only(),
        tm::expected_keys(ml::AHT_URHGAN.len() as u8).unwrap()
    );
    assert!(h.state.key_items.has(KeyItem::MythrilMirror));
    for i in 0..crate::battlefield::AHT_URHGAN.len() {
        assert!(h.state.aht_battlefields.won(i), "{i}");
    }
    let done = h.checkpoint();
    six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE);
    assert_eq!(h.checkpoint().aht, done.aht);
    assert_eq!(rings(&h), [0, 1, 0]);
    assert_eq!(h.state.cop, Default::default());
    assert_eq!(h.state.zilart, Default::default());
    // The finished line Continues cold exactly, twice; the r9 shape refuses
    // it unchanged.
    six::place(&mut h, tm::WHITEGATE_SCENE);
    let finished = h.checkpoint();
    continues_exactly(&finished, tm::WHITEGATE_SCENE);
    let mut r9 = fixture(false);
    let untouched = r9.checkpoint();
    assert!(r9
        .restore(finished)
        .err()
        .unwrap()
        .contains("beyond Ragnarok"));
    assert_eq!(r9.checkpoint(), untouched);
}

#[test]
fn each_ring_can_be_the_choice_exactly_once() {
    let mut h = at_ragnarok(true);
    to_step(&mut h, ml::THE_EMPRESS_CROWNED, tm::RINGS[0]);
    six::place(&mut h, tm::WHITEGATE_SCENE);
    let due = h.checkpoint();
    continues_exactly(&due, tm::WHITEGATE_SCENE);
    for (i, ring) in tm::RINGS.into_iter().enumerate() {
        let mut h = cold(&due, tm::WHITEGATE_SCENE, true).unwrap();
        assert!(open_gate(&mut h));
        assert!(choose(&mut h, ring));
        let mut expected = [0; 3];
        expected[i] = 1;
        assert_eq!(rings(&h), expected);
        assert_eq!(held(&h, tm::STANDARD), 1);
        assert_eq!(h.state.aht.completed(), ml::ETERNAL_MERCENARY);
        // No second ring: not the same, not another, not after a discard.
        let chosen = h.checkpoint();
        for again in tm::RINGS {
            assert!(h.state.aht_ring_blocker(again).is_some());
            assert!(!choose(&mut h, again));
            assert_eq!(h.checkpoint(), chosen);
        }
        six::send(&mut h, Command::CloseDialogue);
        assert!(six::send(
            &mut h,
            Command::DiscardItem {
                item: ring,
                count: 1,
                expected: 1,
            }
        ));
        assert_eq!(rings(&h), [0, 0, 0]);
        assert!(open_gate(&mut h));
        for again in tm::RINGS {
            assert!(!choose(&mut h, again));
        }
        assert_eq!(rings(&h), [0, 0, 0]);
        assert_eq!(h.state.aht.completed(), ml::ETERNAL_MERCENARY);
        // The choice Continues cold exactly; so does the discarded ring.
        continues_exactly(&chosen, tm::WHITEGATE_SCENE);
        six::place(&mut h, tm::WHITEGATE_SCENE);
        continues_exactly(&h.checkpoint(), tm::WHITEGATE_SCENE);
        // Then the line finishes with the crown.
        six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
        assert!(h.state.aht.finished());
        assert_eq!(held(&h, tm::CROWN), 1);
    }
    // Only the three rings are a choice: anything else is refused before it
    // reaches the authority, on encode and on decode.
    let bad = Request {
        sequence: 1,
        command: Command::ChooseAhtUrhganRing(Item::GloryCrown),
    };
    assert!(bad.encode().is_err());
    let mut bytes = Request {
        sequence: 1,
        command: Command::ChooseAhtUrhganRing(tm::RINGS[2]),
    }
    .encode()
    .unwrap();
    assert_eq!(bytes[9], 251);
    assert_eq!(
        Request::decode(&bytes).unwrap().command,
        Command::ChooseAhtUrhganRing(tm::RINGS[2])
    );
    bytes[20..24].copy_from_slice(&(Item::ImperialStandard as u32).to_le_bytes());
    assert!(Request::decode(&bytes).is_err());
    bytes[20..24].copy_from_slice(&(tm::RINGS[0] as u32).to_le_bytes());
    bytes[25] = 1;
    assert!(Request::decode(&bytes).is_err());
}

#[test]
fn finale_steps_cannot_be_taken_out_of_order() {
    let mut h = fixture(true);
    six::to_step(&mut h, ml::NASHMEIRAS_PLEA);
    // Before Ragnarok is due nothing of the finale answers.
    let before = h.checkpoint();
    six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE);
    assert!(open_gate(&mut h));
    assert!(!h.state.aht_ring_dialogue());
    assert!(!choose(&mut h, tm::RINGS[0]));
    six::send(&mut h, Command::CloseDialogue);
    assert_eq!(h.state.aht, before.aht);
    six::to_step(&mut h, ml::RAGNAROK);
    // Ragnarok due: the gate and the ring do nothing.
    six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE);
    assert!(open_gate(&mut h));
    assert!(!choose(&mut h, tm::RINGS[0]));
    six::send(&mut h, Command::CloseDialogue);
    assert_eq!(h.state.aht.completed(), ml::RAGNAROK);
    // Imperial Coronation due: Naja and the ring do nothing.
    six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::IMPERIAL_CORONATION);
    six::place(&mut h, tm::WHITEGATE_SCENE);
    assert!(!h.state.aht_ring_dialogue());
    assert!(!choose(&mut h, tm::RINGS[2]));
    assert_eq!(h.state.aht.completed(), ml::IMPERIAL_CORONATION);
    assert_eq!(rings(&h), [0, 0, 0]);
    // The gate completes the coronation, then offers the ring.
    assert!(open_gate(&mut h));
    assert_eq!(h.state.aht.completed(), ml::THE_EMPRESS_CROWNED);
    assert!(h.state.aht_ring_dialogue());
    six::send(&mut h, Command::CloseDialogue);
    six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE);
    // The Empress Crowned due: the choice needs the gate's open dialogue,
    // standing at it, and two free bag slots.
    assert_eq!(h.state.aht.completed(), ml::THE_EMPRESS_CROWNED);
    six::place(&mut h, tm::WHITEGATE_SCENE);
    assert!(!choose(&mut h, tm::RINGS[0]));
    // Naja's dialogue open instead of the gate's.
    h.state.player.position = six::SPOTS[six::speakers(tm::WHITEGATE_SCENE)
        .iter()
        .position(|(id, ..)| *id == tm::NAJA_SALAHEEM)
        .unwrap()]
    .1;
    six::send(&mut h, Command::Interact);
    assert_eq!(h.state.conversation.npc_id(), Some(tm::NAJA_SALAHEEM));
    assert!(!h.state.aht_ring_dialogue());
    assert!(!choose(&mut h, tm::RINGS[0]));
    six::send(&mut h, Command::CloseDialogue);
    let due = h.checkpoint();
    let mut full = cold(&due, tm::WHITEGATE_SCENE, true).unwrap();
    let mut filler = (1..23040)
        .filter_map(|id| Item::decode(id).ok())
        .filter(|i| {
            crate::loadout::definition(*i).is_none()
                && crate::equipment::definition(*i).is_none()
                && !tm::RINGS.contains(i)
                && ![tm::STANDARD, tm::CROWN].contains(i)
        });
    while full.state.inventory.used() < full.state.inventory.capacity() - 1 {
        let item = filler.next().unwrap();
        full.state.inventory.add(item, 1);
    }
    assert!(open_gate(&mut full));
    assert!(full.state.aht_ring_dialogue());
    assert!(full
        .state
        .aht_ring_blocker(tm::RINGS[0])
        .unwrap()
        .contains("two bag slots"));
    assert!(!choose(&mut full, tm::RINGS[0]));
    assert_eq!(full.state.aht.completed(), ml::THE_EMPRESS_CROWNED);
    assert_eq!(rings(&full), [0, 0, 0]);
    // Eternal Mercenary: Naja waits for room for the crown.
    let mut h = cold(&due, tm::WHITEGATE_SCENE, true).unwrap();
    assert!(open_gate(&mut h));
    assert!(choose(&mut h, tm::RINGS[0]));
    six::send(&mut h, Command::CloseDialogue);
    six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE);
    assert_eq!(h.state.aht.completed(), ml::ETERNAL_MERCENARY);
    let mut filler = (1..23040)
        .filter_map(|id| Item::decode(id).ok())
        .filter(|i| {
            crate::loadout::definition(*i).is_none()
                && crate::equipment::definition(*i).is_none()
                && !tm::RINGS.contains(i)
                && ![tm::STANDARD, tm::CROWN].contains(i)
        });
    let mut last = None;
    while h.state.inventory.used() < h.state.inventory.capacity() {
        let item = filler.next().unwrap();
        if h.state.inventory.add(item, 1) {
            last = Some(item);
        }
    }
    h.refresh_task_pages();
    assert_eq!(six::pages(&h, tm::NAJA_SALAHEEM), vec![tm::CROWN_ROOM]);
    six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(h.state.aht.completed(), ml::ETERNAL_MERCENARY);
    assert_eq!(held(&h, tm::CROWN), 0);
    let last = last.unwrap();
    let count = h.state.inventory.count(last);
    assert!(h.state.inventory.remove(last, count));
    six::talk_to(&mut h, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert!(h.state.aht.finished());
    assert_eq!(held(&h, tm::CROWN), 1);
}

#[test]
fn the_finale_needs_its_policy_and_refuses_its_records_elsewhere() {
    // The r9 shape: the line keeps the Ragnarok stop; Naja names the wait
    // and does not offer Ragnarok; the gate offers no ring.
    let mut r9 = at_ragnarok(false);
    six::talk_to(&mut r9, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    six::talk_to(&mut r9, tm::WHITEGATE_SCENE, tm::IMPERIAL_WHITEGATE);
    assert_eq!(r9.state.aht.completed(), ml::RAGNAROK);
    assert_eq!(
        six::pages(&r9, tm::NAJA_SALAHEEM).last().unwrap(),
        tm::RAGNAROK_NOTE
    );
    assert!(open_gate(&mut r9));
    assert!(!choose(&mut r9, tm::RINGS[0]));
    six::send(&mut r9, Command::CloseDialogue);
    six::place(&mut r9, tm::NYZUL_SCENE);
    assert_eq!(
        six::pages(&r9, tm::NYZUL_MARK).last().unwrap(),
        tm::RAGNAROK_NOTE
    );
    // An r9 stop save Continues exactly in the r10 shape, and the line goes
    // on from it.
    six::place(&mut r9, tm::WHITEGATE_SCENE);
    let r9_stop = r9.checkpoint();
    continues_exactly(&r9_stop, tm::WHITEGATE_SCENE);
    let mut on = cold(&r9_stop, tm::WHITEGATE_SCENE, true).unwrap();
    six::talk_to(&mut on, tm::WHITEGATE_SCENE, tm::NAJA_SALAHEEM);
    assert_eq!(on.state.aht.completed(), ml::IMPERIAL_CORONATION);
    // The builder needs the 28H capability and is pre-creation only.
    let mut bare = bard_actions::tests::hostile_fixture(75, true, true, true);
    bare.state.toau_available = true;
    bare.state.toau_missions = true;
    bare.state.toau_chapter_one = true;
    bare.state.toau_chapter_two = true;
    bare.state.toau_chapter_three = true;
    bare.state.toau_chapter_four = true;
    bare.state.toau_chapter_five = true;
    assert!(bare.with_toau_finale(true).is_err());
    assert!(fixture(true).with_toau_finale(true).is_err());
    // Saves at each finale step and the finished line are refused unchanged
    // by r9, r8 and without the policy, and Continue exactly in r10.
    let mut h = at_ragnarok(true);
    to_step(&mut h, ml::IMPERIAL_CORONATION, tm::RINGS[2]);
    let coronation = h.checkpoint();
    to_step(&mut h, ml::THE_EMPRESS_CROWNED, tm::RINGS[2]);
    let crowned = h.checkpoint();
    to_step(&mut h, ml::ETERNAL_MERCENARY, tm::RINGS[2]);
    let mercenary = h.checkpoint();
    assert_eq!(mercenary.inventory.count(tm::RINGS[2]), 1);
    to_step(&mut h, ml::AHT_URHGAN.len() as u8, tm::RINGS[2]);
    let finished = h.checkpoint();
    assert!(finished.aht.finished());
    let saves = [
        coronation.clone(),
        crowned.clone(),
        mercenary.clone(),
        finished.clone(),
    ];
    for cp in &saves {
        for (toau, missions, six_, five_) in [
            (true, true, true, true),
            (true, true, false, true),
            (true, true, false, false),
            (false, false, false, false),
        ] {
            let mut refuse = fixture(false);
            refuse.state.toau_available = toau;
            refuse.state.toau_missions = missions;
            refuse.state.toau_chapter_six = six_;
            refuse.state.toau_chapter_five = five_;
            six::place(&mut refuse, tm::WHITEGATE_SCENE);
            let untouched = refuse.checkpoint();
            let err = refuse.restore(cp.clone()).err().unwrap();
            assert!(!err.contains("population identity"), "{err}");
            assert_eq!(refuse.checkpoint(), untouched);
        }
        continues_exactly(cp, tm::WHITEGATE_SCENE);
    }
    // A save holding only a finale item, with no Aht Urhgan progress, is
    // refused without the missions.
    let mut stray = fixture(true);
    six::place(&mut stray, tm::WHITEGATE_SCENE);
    let mut lone = stray.checkpoint();
    assert!(lone.inventory.add(tm::STANDARD, 1));
    for missions in [false, true] {
        let mut refuse = fixture(true);
        refuse.state.toau_missions = missions;
        six::place(&mut refuse, tm::WHITEGATE_SCENE);
        let untouched = refuse.checkpoint();
        assert!(refuse.restore(lone.clone()).is_err());
        assert_eq!(refuse.checkpoint(), untouched);
    }
    // Tampering: a ring or the standard before the choice; a second ring
    // (bag or storage); a second standard in storage; the crown before the
    // line ends; the line finished without having chosen is fine (the ring
    // may be discarded).
    let mut early_ring = crowned.clone();
    assert!(early_ring.inventory.add(tm::RINGS[0], 1));
    let mut early_standard = crowned.clone();
    assert!(early_standard.inventory.add(tm::STANDARD, 1));
    let mut two_rings = mercenary.clone();
    assert!(two_rings.inventory.add(tm::RINGS[0], 1));
    let mut stored_ring = mercenary.clone();
    stored_ring.storage = stored_with(&stored_ring, tm::RINGS[1]);
    let mut stored_standard = mercenary.clone();
    stored_standard.storage = stored_with(&stored_standard, tm::STANDARD);
    let mut early_crown = mercenary.clone();
    assert!(early_crown.inventory.add(tm::CROWN, 1));
    for bad in [
        early_ring,
        early_standard,
        two_rings,
        stored_ring,
        stored_standard,
        early_crown,
    ] {
        let err = cold(&bad, tm::WHITEGATE_SCENE, true).err().unwrap();
        assert!(err.contains("rewards disagree"), "{err}");
    }
    let mut discarded = finished.clone();
    assert!(discarded.inventory.remove(tm::RINGS[2], 1));
    continues_exactly(&discarded, tm::WHITEGATE_SCENE);
    // Progress cannot run past the end, and the ledger must agree.
    let mut lost = finished.clone();
    lost.aht_battlefields = crate::battlefield::Ledger::<AhtUrhgan>::default();
    assert!(cold(&lost, tm::WHITEGATE_SCENE, true).is_err());
}

/// `cp`'s storage with one `item` deposited (a test-only forgery).
fn stored_with(cp: &Checkpoint, item: Item) -> crate::storage::Storage {
    let mut storage = cp.storage;
    let mut bag = crate::inventory::Bag::default();
    assert!(bag.add(item, 1));
    assert!(storage.transfer(&mut bag, item, 1, 1, true));
    storage
}

#[test]
fn every_finale_step_continues_cold_exactly() {
    let mut h = at_ragnarok(true);
    for target in ml::RAGNAROK..=ml::AHT_URHGAN.len() as u8 {
        to_step(&mut h, target, tm::RINGS[0]);
        six::place(&mut h, tm::WHITEGATE_SCENE);
        let cp = h.checkpoint();
        continues_exactly(&cp, tm::WHITEGATE_SCENE);
        // The restored state offers exactly what the live one did.
        let resumed = cold(&cp, tm::WHITEGATE_SCENE, true).unwrap();
        for id in [tm::NAJA_SALAHEEM, tm::IMPERIAL_WHITEGATE] {
            assert_eq!(six::pages(&resumed, id), six::pages(&h, id), "{target}");
        }
    }
    assert!(h.state.aht.finished());
}
