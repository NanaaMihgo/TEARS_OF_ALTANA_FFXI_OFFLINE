//! Every saved stage of every mission line leads on to the line's end, and a
//! step keeps its number.
use super::*;
use crate::other_nations::{Performed, State, MAX_STAGE};

/// A character of `nation` at `rank`'s saved `stage`.
fn at(nation: Nation, rank: u8, stage: u8) -> State {
    let mut s = State::default();
    s.adopt(nation).unwrap();
    for r in 1..rank {
        for _ in routes::walk(line(nation, r).unwrap()) {
            s.perform_step(nation).unwrap();
        }
        assert_eq!(s.progress(nation).rank(), r);
    }
    s.perform_step(nation).unwrap();
    s.collect(nation, stage);
    assert_eq!(s.progress(nation).stage(), stage);
    s
}

/// Every way on from `s` ends the rank; returns the longest.
fn finishes(s: State, nation: Nation, rank: u8, seen: &mut Vec<u8>) -> usize {
    let (line, p) = s.line().unwrap();
    assert_eq!((line.rank, p.rank() + 1), (rank, rank));
    let open: Vec<usize> = choices(line, p.active(), p.stage()).collect();
    assert!(
        !open.is_empty(),
        "{nation:?} {rank}: stage {} leads nowhere",
        p.stage()
    );
    let mut longest = 0;
    for step in open {
        assert!(line.step(step).is_some());
        let mut next = s;
        let done = next.perform_choice(nation, step).unwrap();
        // The record opens again as it was written.
        assert_eq!(State::decode(&next.encode()).unwrap(), next);
        if matches!(done, Performed::Completed(_)) {
            continue;
        }
        let stage = next.progress(nation).stage();
        assert!(stage <= MAX_STAGE);
        if seen.contains(&stage) {
            continue;
        }
        seen.push(stage);
        longest = longest.max(1 + finishes(next, nation, rank, seen));
    }
    longest
}

#[test]
fn a_save_in_the_middle_of_any_mission_goes_on_to_its_end() {
    let mut checked = 0;
    for l in &LINES {
        // The stages older versions saved: the line's own steps and its
        // fork's. Then those of today.
        let fork = l.fork().map_or(0, |f| f.steps.len());
        let old = (0..l.steps.len() - 1).chain(FORK_STAGE..FORK_STAGE + fork);
        let new = EXTRA_STAGE..EXTRA_STAGE + routes::extras(l).len();
        for stage in old.chain(new) {
            if routes::ends(l, stage) && stage >= EXTRA_STAGE {
                continue;
            }
            let s = at(l.nation, l.rank, stage as u8);
            finishes(s, l.nation, l.rank, &mut vec![stage as u8]);
            checked += 1;
        }
        // And from the acceptance, by every route.
        let mut s = at(l.nation, l.rank, 0);
        s.collect(l.nation, 0);
        finishes(s, l.nation, l.rank, &mut vec![0]);
    }
    assert!(checked > 280, "{checked}");
}

#[test]
fn an_older_save_keeps_its_mission() {
    let (b, w) = (Nation::Bastok, Nation::Windurst);
    // The step that came next before the routes changed, and the one that
    // comes now: the same mission, and nothing already done is asked again.
    for (nation, rank, stage, then, now) in [
        // Two magicites found in the old order: the third.
        (b, 4, 4, 5, 5),
        (w, 4, 3, 4, 4),
        // Past the embassy: home.
        (b, 4, 7, 8, 8),
        (w, 4, 7, 8, 8),
        // The doll counts to five if it had begun.
        (w, 2, 8, 9, EXTRA_STAGE),
        (w, 2, 10, 11, 11),
        // The laboratory done: the fountain's scene. The Aces met: the rest.
        (w, 6, 2, 3, EXTRA_STAGE + 1),
        (w, 6, 3, 4, 4),
        (w, 6, 8, 9, 9),
        // Werei's letter taken to Gumbah: Karst.
        (b, 7, 7, 8, 9),
        (b, 7, 8, 9, 9),
        // Rings gathered in the old order.
        (w, 8, 7, 8, EXTRA_STAGE),
        (w, 8, 8, 9, 9),
        (w, 8, 11, 12, 12),
        // The Galka seen: Iron Eater.
        (b, 8, 12, 13, 13),
        // The three verses: to the Vestal Chamber, by way of Apururu or not.
        (w, 10, 4, 5, 6),
        (w, 10, 5, 6, 6),
        (w, 10, 14, 15, EXTRA_STAGE),
    ] {
        let l = line(nation, rank).unwrap();
        assert_eq!(next_step(l, true, stage), Some(now), "{nation:?} {rank}");
        assert_eq!(
            l.step(then).unwrap().mission,
            l.step(now).unwrap().mission,
            "{nation:?} {rank} {stage}"
        );
    }
}

#[test]
fn the_magicites_offerings_rings_and_verses_come_in_any_order() {
    for (nation, rank, before, members) in [
        (Nation::Windurst, 1, 9, vec![10, 11]),
        (Nation::Bastok, 4, 2, vec![3, 4, 5]),
        (Nation::Windurst, 4, 2, vec![3, 4, 5]),
        (
            Nation::Windurst,
            8,
            7,
            vec![EXTRA_STAGE, EXTRA_STAGE + 1, EXTRA_STAGE + 2],
        ),
        (Nation::Windurst, 10, 1, vec![2, 3, 4]),
    ] {
        let l = line(nation, rank).unwrap();
        let start = at(nation, rank, before);
        let mut stages = Vec::new();
        for first in &members {
            let mut s = start;
            let mut left = members.clone();
            let mut next = *first;
            let mut taken = Vec::new();
            while !left.is_empty() {
                let p = s.progress(nation);
                assert_eq!(choices(l, true, p.stage()).collect::<Vec<_>>(), left);
                let text = journal(l, true, p.stage()).unwrap();
                assert_eq!(text.starts_with("In any order:"), left.len() > 1);
                taken.extend(routes::takes(l, true, p.stage(), next));
                assert!(taken.is_empty() || left.len() == 1, "only when complete");
                s.perform_choice(nation, next).unwrap();
                // None is asked for twice.
                assert!(s.perform_choice(nation, next).is_none());
                left.retain(|m| *m != next);
                next = left.last().copied().unwrap_or_default();
            }
            stages.push(s.progress(nation).stage());
            let whole: Vec<KeyItem> = members
                .iter()
                .flat_map(|m| l.step(*m).unwrap().take.iter().copied())
                .collect();
            assert_eq!(taken, whole);
        }
        // Whatever the order, the set ends at its last member's number.
        let last = *members.last().unwrap() as u8;
        assert!(stages.iter().all(|s| *s == last), "{stages:?}");
    }
}

#[test]
fn the_other_openings_of_five_one_accept_it() {
    for nation in [Nation::Bastok, Nation::Windurst] {
        let mut s = State::default();
        s.adopt(nation).unwrap();
        for r in 1..5 {
            for _ in routes::walk(line(nation, r).unwrap()) {
                s.perform_step(nation).unwrap();
            }
        }
        let mut guard = s;
        assert_eq!(guard.perform_step(nation), Some(Performed::Accepted));
        assert_eq!(guard.progress(nation).stage(), 0);
        assert_eq!(
            s.perform_choice(nation, EXTRA_STAGE),
            Some(Performed::Accepted)
        );
        let p = s.progress(nation);
        assert!(p.active());
        let l = line(nation, 5).unwrap();
        // Both ways hand over the same key item and take the dispatch.
        assert_eq!(next_step(l, true, p.stage()), Some(2));
        let keys = |i: usize| (l.step(i).unwrap().grant, l.step(i).unwrap().take);
        assert_eq!(keys(EXTRA_STAGE), (keys(1).0, keys(0).1));
    }
}

#[test]
fn the_added_steps_are_numbered_apart() {
    assert!(EXTRAS.iter().all(|e| e.steps.len() <= 64));
    for l in &LINES {
        let mut seen = std::collections::BTreeSet::new();
        for (i, step) in l.all_steps() {
            assert!(seen.insert(i), "{:?} {} {i}", l.nation, l.rank);
            assert_eq!(l.step(i), Some(step));
        }
        // A partly done set's codes lie past them all.
        assert!(seen.last().unwrap() < &routes::SET_STAGE);
        assert_eq!(next_step(l, true, MAX_STAGE), None);
    }
    // Numbers saves hold; never another's.
    assert_eq!((FORK_STAGE, EXTRA_STAGE, routes::SET_STAGE), (40, 64, 128));
    let w8 = line(Nation::Windurst, 8).unwrap();
    assert_eq!(routes::stage_after(w8, true, 7, EXTRA_STAGE + 1), Some(130));
}
