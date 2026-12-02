//! The quest log's Abyssea line (`content/lsb/quest-chains.tsv`, log 8):
//! the record's quests mirrored into the ledger, the area quests begun at
//! their maws and paid by their count, and Joachim's quests that count them.
use super::abyssea_tests::{area, la_theine};
use super::*;
use crate::abyssea as ab;
use crate::lsb_talk::Show;
use crate::quest_log::{self as ql, Status};

fn event(h: &Authority) -> Option<u16> {
    match h.state.resident_talk.map(|c| c.show) {
        Some(Show::Event { event, .. }) => Some(event),
        _ => None,
    }
}

fn at_minute(h: &mut Authority, minute: u64) {
    h.state.as_mut().clock =
        crate::clock::WorldClock::decode(minute * crate::clock::TICKS_PER_MINUTE).unwrap();
}

fn done_truth() -> ab::Record {
    let mut r = ab::Record::default();
    assert!(r.journey_arrived() && r.journey_done());
    assert!(r.truth_entered() && r.truth_done());
    r
}

fn complete(h: &mut Authority, id: u16) {
    h.state.as_mut().quest_log.mark(8, id, Status::Completed);
}

#[test]
fn the_record_marks_its_quests_and_dawn_of_death_in_the_ledger() {
    let mut h = la_theine();
    abyssea_actions::sync_ledger(h.state.as_mut());
    assert_eq!(h.state.quest_log.status(8, 160), Status::Available);
    h.state.as_mut().abyssea = done_truth();
    abyssea_actions::sync_ledger(h.state.as_mut());
    let l = h.state.quest_log;
    assert_eq!(
        (l.status(8, 160), l.status(8, 161), l.status(8, 162)),
        (Status::Completed, Status::Completed, Status::Accepted)
    );
    // Never lowered.
    complete(&mut h, 162);
    abyssea_actions::sync_ledger(h.state.as_mut());
    assert_eq!(h.state.quest_log.status(8, 162), Status::Completed);
}

#[test]
fn an_area_quest_begins_at_its_maw_and_pays_by_the_count_of_area_quests() {
    let maw = ab::maws()
        .iter()
        .find(|m| m.zone == 102 && m.side == ab::Side::Entrance)
        .unwrap();
    let mut h = area(102, maw.position);
    let gigas = ql::chain(8, 163).unwrap();
    // Not before Dawn of Death is under way.
    assert!(!quest_log_actions::talk(h.state.as_mut(), maw.id));
    let record = done_truth();
    h.state.as_mut().abyssea = record;
    abyssea_actions::sync_ledger(h.state.as_mut());
    // Not without a Traverser Stone.
    assert!(h.state.as_mut().abyssea.spend_stones(1));
    assert!(!quest_log_actions::talk(h.state.as_mut(), maw.id));
    h.state.as_mut().abyssea = record;
    assert!(quest_log_actions::talk(h.state.as_mut(), maw.id));
    assert_eq!(event(&h), Some(9));
    assert_eq!(h.state.quest_log.status(8, 163), Status::Accepted);
    // Briareus' defeat in Abyssea - La Theine, then the way back.
    assert_eq!(h.state.quest_log.chain_fells(132, "Briareus"), vec![gigas]);
    assert!(!h.state.as_mut().quest_log.advance(gigas));
    quest_log_actions::arrive(h.state.as_mut());
    assert_eq!(h.state.quest_log.status(8, 163), Status::Completed);
    // The first area quest pays the second Lunar Abyssite (a second atma
    // slot once the first is bought), named in the closing event.
    assert_eq!(h.state.abyssea.lunar(), 1);
    assert!(!h.state.abyssea.first_lunar());
    let (zone, ev, _, params) = h.state.maw_event.unwrap();
    assert_eq!((zone, ev, params.unwrap()[0]), (102, 10, 1440));
    // The second pays the Ivory Abyssite of Fortune.
    let peiste = ql::chain(8, 164).unwrap();
    let l = &mut h.state.as_mut().quest_log;
    while !l.advance(peiste) {}
    assert_eq!(
        abyssea_actions::zone_quest_reward(h.state.as_mut(), peiste),
        Some(1397)
    );
    assert!(h.state.quest_log.has_key(1397));
    assert_eq!(ql::key_item_name(1397), "Ivory Abyssite of Fortune");
    // The record keeps the Lunar Abyssites through a save.
    let a = h.state.abyssea;
    let back = ab::Record::decode_with_atma(&a.encode(), &a.encode_atma()).unwrap();
    assert_eq!(back, a);
}

#[test]
fn jugner_forests_wotg_maw_does_not_begin_the_beast_of_bastore() {
    let entrance = ab::maws()
        .iter()
        .find(|m| m.zone == 104 && m.side == ab::Side::Entrance)
        .unwrap();
    let wotg = crate::lsb_npcs::rows()
        .iter()
        .find(|r| r.zone == 104 && r.name == "Cavernous Maw" && r.id != entrance.id)
        .unwrap()
        .id;
    let mut h = area(104, entrance.position);
    h.state.as_mut().abyssea = done_truth();
    abyssea_actions::sync_ledger(h.state.as_mut());
    assert!(!quest_log_actions::talk(h.state.as_mut(), wotg));
    assert!(quest_log_actions::talk(h.state.as_mut(), entrance.id));
    assert_eq!(event(&h), Some(48));
    assert_eq!(h.state.quest_log.status(8, 172), Status::Accepted);
}

#[test]
fn joachim_counts_the_area_quests_and_the_line_runs_to_death_and_rebirth() {
    let joachim = crate::lsb_npcs::row(ab::JOACHIM).unwrap().position;
    let mut h = area(ab::PORT_JEUNO, joachim + glam::Vec3::new(3., 0., 0.));
    h.state.as_mut().abyssea = done_truth();
    abyssea_actions::sync_ledger(h.state.as_mut());
    let talk = |h: &mut Authority| quest_log_actions::talk(h.state.as_mut(), ab::JOACHIM);
    assert!(!talk(&mut h), "no area quest begun");
    // A Goldstruck Gigas under way: The Forbidden Frontier begins.
    assert!(!h
        .state
        .as_mut()
        .quest_log
        .advance(ql::chain(8, 163).unwrap()));
    assert!(talk(&mut h));
    assert_eq!(event(&h), Some(331));
    assert_eq!(h.state.quest_log.status(8, 166), Status::Accepted);
    assert!(!talk(&mut h), "its three are not done");
    // Two area quests done: Dawn of Death still waits for a third.
    complete(&mut h, 163);
    complete(&mut h, 164);
    assert!(!talk(&mut h));
    complete(&mut h, 165);
    // Dawn of Death (333) first, then The Forbidden Frontier (332).
    assert!(talk(&mut h));
    assert_eq!(event(&h), Some(333));
    assert_eq!(h.state.quest_log.status(8, 162), Status::Completed);
    assert!(talk(&mut h));
    assert_eq!(event(&h), Some(332));
    assert_eq!(h.state.quest_log.status(8, 166), Status::Completed);
    assert!(!talk(&mut h));
    // First Contact: La Theine's ??? from 18:00 to 5:00.
    let qm3 = ql::points()
        .iter()
        .find(|p| p.zone == 102 && p.name == "qm3")
        .unwrap();
    let mut theine = area(102, glam::Vec3::new(qm3.at[0], -qm3.at[1], qm3.at[2]));
    theine.state.as_mut().quest_log = h.state.quest_log;
    at_minute(&mut theine, 12 * 60);
    assert!(!quest_log_actions::talk(theine.state.as_mut(), qm3.id));
    at_minute(&mut theine, 19 * 60);
    assert!(quest_log_actions::talk(theine.state.as_mut(), qm3.id));
    assert_eq!(event(&theine), Some(11));
    assert_eq!(theine.state.quest_log.status(8, 167), Status::Completed);
    h.state.as_mut().quest_log = theine.state.quest_log;
    // An Officer and a Pirate; Heart of Madness waits for five.
    assert!(talk(&mut h));
    assert_eq!(event(&h), Some(334));
    assert!(!talk(&mut h));
    // (Scars of Abyssea begins first: two of its three are done.)
    complete(&mut h, 172);
    complete(&mut h, 173);
    for e in [337, 335] {
        assert!(talk(&mut h), "{e}");
        assert_eq!(event(&h), Some(e));
    }
    // Tenuous Existence: the ??? at night, then Joachim.
    theine.state.as_mut().quest_log = h.state.quest_log;
    assert!(quest_log_actions::talk(theine.state.as_mut(), qm3.id));
    assert_eq!(event(&theine), Some(12));
    h.state.as_mut().quest_log = theine.state.quest_log;
    assert!(talk(&mut h));
    assert_eq!(event(&h), Some(336));
    assert_eq!(h.state.quest_log.status(8, 170), Status::Completed);
    // Champions of Abyssea waits for seven.
    assert!(!talk(&mut h));
    // (Scars of Abyssea ends and Heroes of Abyssea begins on the way.)
    complete(&mut h, 174);
    complete(&mut h, 176);
    for e in [338, 340, 342] {
        assert!(talk(&mut h), "{e}");
        assert_eq!(event(&h), Some(e));
    }
    assert_eq!(h.state.quest_log.status(8, 175), Status::Completed);
    // A Sea Dog's Summons: the Hall of the Gods from 18:00 to 5:00.
    let mut hall = area(251, glam::Vec3::ZERO);
    hall.state.as_mut().quest_log = h.state.quest_log;
    at_minute(&mut hall, 12 * 60);
    quest_log_actions::arrive(hall.state.as_mut());
    assert_eq!(hall.state.quest_log.status(8, 180), Status::Available);
    at_minute(&mut hall, 23 * 60);
    quest_log_actions::arrive(hall.state.as_mut());
    assert_eq!(hall.state.quest_log.status(8, 180), Status::Completed);
    assert_eq!(hall.state.maw_event.map(|e| (e.0, e.1)), Some((251, 6)));
    // Heroes of Abyssea ends, then Death and Rebirth once all nine are done.
    h.state.as_mut().quest_log = hall.state.quest_log;
    assert!(!talk(&mut h));
    complete(&mut h, 177);
    complete(&mut h, 178);
    for e in [341, 343] {
        assert!(talk(&mut h), "{e}");
        assert_eq!(event(&h), Some(e));
    }
    assert_eq!(h.state.quest_log.status(8, 179), Status::Completed);
    hall.state.as_mut().quest_log = h.state.quest_log;
    quest_log_actions::arrive(hall.state.as_mut());
    assert_eq!(hall.state.quest_log.status(8, 181), Status::Completed);
    assert_eq!(hall.state.maw_event.map(|e| e.1), Some(7));
}

#[test]
fn the_abyssea_rows_read_their_hour_tally_and_begun_gates() {
    assert!(ql::dusk(18 * 60) && ql::dusk(4 * 60 + 59) && ql::dusk(0));
    assert!(!ql::dusk(5 * 60) && !ql::dusk(17 * 60 + 59));
    let dawn = ql::chain(8, 162).unwrap();
    let (n, quests) = dawn.steps[0].tally.clone().unwrap();
    assert_eq!((n, quests.len()), (3, 9));
    assert_eq!(dawn.after, vec![(8, 161)]);
    let gigas = ql::chain(8, 163).unwrap();
    assert_eq!(gigas.begun, vec![(8, 162)]);
    assert!(gigas.steps[0].stone && gigas.steps[1].fell && gigas.steps[2].arrive);
    assert!(ql::chain(8, 180).unwrap().steps[0].dusk);
    // A gate row out of place is refused.
    let quest = "quest\t8\t200\tX\t0\t-\t-\t0\t-\t0\t-\t-\t-\n";
    let step = "step\t246\tJoachim\t1\t-\tany\n";
    assert!(ql::parse_chains(&format!("{quest}{step}begun\t8:162\n")).is_err());
    assert!(ql::parse_chains(&format!("{quest}{step}tally\t2\t8:163\n")).is_err());
    assert!(ql::parse_chains(&format!("{quest}dusk\n")).is_err());
    assert!(ql::parse_chains(&format!("{quest}{step}tally\t1\t8:999\n")).is_err());
    assert!(ql::parse_chains(&format!("{quest}begun\t8:162\n{step}stone\ndusk\n")).is_ok());
}
