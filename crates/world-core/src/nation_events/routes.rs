//! The order of a line's steps where it is not simply one after the other.
//!
//! A saved stage is the number of the last step done, so a step keeps its
//! number for good: a save in the middle of any mission must mean the same
//! thing in every later version. What changed since a line was first saved is
//! written here instead of into the numbers:
//!
//! - [`EXTRAS`]: steps added to a line later, numbered from [`EXTRA_STAGE`];
//! - [`HOPS`]: which step follows another one when it is not the next number.
//!   A step no hop leads to any more is still carried out by a character whose
//!   save stands on it, and it leads back into the line;
//! - [`ENDS`]: the steps that end a mission line before its last number;
//! - [`SETS`]: steps that may be done in any order. A save from before the set
//!   holds the number of the last one done in the old order, which still says
//!   the same; any other part of a set has a code of its own from
//!   [`SET_STAGE`];
//! - [`OPENINGS`]: another way to accept a rank's first mission;
//! - [`FROM`]: an arrival that counts only from one neighbouring area.
//!
//! The orders are LandSandBoat's (`scripts/missions/bastok`,
//! `scripts/missions/windurst`), read as a behaviour reference; no code
//! copied.
use super::*;

/// The number of a line's first added step: clear of the line's own steps and
/// of its fork ([`FORK_STAGE`]).
pub const EXTRA_STAGE: usize = 64;
/// The first code of a partly done set: `SET_STAGE + 8 * set + done`, where
/// bit `k` of `done` says that member `k` is done.
pub const SET_STAGE: usize = 128;
/// The most members of a set.
const SET_SPAN: usize = 8;

/// A place in one nation's rank: its step.
type At = (Nation, u8, usize);

const B: Nation = Nation::Bastok;
const W: Nation = Nation::Windurst;
const X: usize = EXTRA_STAGE;

/// The step after another one.
const HOPS: &[(At, usize)] = &[
    // Bastok 7-2: Karst right after the battle; Gumbah is an after-scene.
    ((B, 7, 7), 9),
    // Bastok 5-1 begun with Naji: on to Fei'Yin.
    ((B, 5, X), 2),
    // Windurst 2-2: the doll's count, then Moreno-Toeno.
    ((W, 2, 8), X),
    ((W, 2, X + TALLY - 1), 14),
    // Windurst 5-1 begun at the Vestal Chamber: on to Fei'Yin.
    ((W, 5, X), 2),
    // Windurst 6-1: the four Jacks, the gate, the fountain's scene, 6-2.
    ((W, 6, 1), X),
    ((W, 6, X), 2),
    ((W, 6, 2), X + 1),
    ((W, 6, X + 1), 10),
    // Windurst 8-2: the three rings, Apururu, Kupipi, the Queens, the wall,
    // Apururu, Shantotto.
    ((W, 8, 7), X),
    ((W, 8, X + 7), 13),
    // Windurst 9-2: from the verses to the Vestal Chamber, and the end.
    ((W, 10, 4), 6),
    ((W, 10, 14), X),
];

/// The steps that end their rank's line.
const ENDS: &[At] = &[
    // 4-1 ends with the embassy's staff in Ru'Lude Gardens.
    (B, 4, 7),
    (W, 4, 7),
    // 8-2 ends with the Galka in the Bastok Mines.
    (B, 8, 12),
    // 9-2 ends on walking into Windurst Walls.
    (W, 10, X),
];

/// Steps done in any order, in the order an older save did them.
const SETS: &[(Nation, u8, &[usize])] = &[
    // 1-3: the two offerings.
    (W, 1, &[10, 11]),
    // 4-1: the three magicites.
    (B, 4, &[3, 4, 5]),
    (W, 4, &[3, 4, 5]),
    // 8-2: the three ministers' rings.
    (W, 8, &[X, X + 1, X + 2]),
    // 9-2: the three verses.
    (W, 10, &[2, 3, 4]),
];

/// Another first step of a rank.
const OPENINGS: &[At] = &[(B, 5, X), (W, 5, X)];

/// An arrival that counts only when it comes from this area.
const FROM: &[(At, u16)] = &[
    // 8-2: into the Bastok Mines from the Zeruhn Mines.
    ((B, 8, 12), 172),
];

/// The steps of a line added since it was first saved.
pub fn extras(line: &Line) -> &'static [Step] {
    EXTRAS
        .iter()
        .find(|e| e.nation == line.nation && e.rank == line.rank)
        .map_or(&[], |e| e.steps)
}

fn of(line: &Line, at: &At) -> bool {
    at.0 == line.nation && at.1 == line.rank
}

/// The step that follows step `done`, where nothing is left of a set.
fn after(line: &Line, done: usize) -> Option<usize> {
    if ends(line, done) {
        // A save from before the line ended here goes on by the old steps.
        return (done + 1 < line.steps.len()).then_some(done + 1);
    }
    if let Some((_, next)) = HOPS.iter().find(|(at, _)| of(line, at) && at.2 == done) {
        return Some(*next);
    }
    let next = done + 1;
    if next < line.steps.len() {
        return Some(next);
    }
    if let Some(k) = next.checked_sub(EXTRA_STAGE) {
        return (k > 0 && k < extras(line).len()).then_some(next);
    }
    let fork = line.fork().filter(|_| next > FORK_STAGE)?;
    match (next - FORK_STAGE).cmp(&fork.steps.len()) {
        std::cmp::Ordering::Less => Some(next),
        std::cmp::Ordering::Equal => Some(fork.back),
        std::cmp::Ordering::Greater => None,
    }
}

/// The sets of a line, with the place of each among all of them.
fn sets(line: &Line) -> impl Iterator<Item = (usize, &'static [usize])> + '_ {
    SETS.iter()
        .filter(|(n, r, _)| *n == line.nation && *r == line.rank)
        .enumerate()
        .map(|(i, (_, _, members))| (i, *members))
}

/// The set a character stands at with `stage`, with the members it has done.
fn open_set(line: &Line, active: bool, stage: usize) -> Option<(usize, &'static [usize], usize)> {
    if !active {
        return None;
    }
    if let Some(code) = stage.checked_sub(SET_STAGE) {
        let (i, members) = sets(line).nth(code / SET_SPAN)?;
        let done = code % SET_SPAN;
        return (done < (1 << members.len()) - 1).then_some((i, members, done));
    }
    sets(line).find_map(|(i, members)| {
        // The last one done of the old order, or the step before them all.
        let done = match members.iter().position(|m| *m == stage) {
            Some(k) => k + 1,
            None if after(line, stage) == Some(members[0]) => 0,
            None => return None,
        };
        (done < members.len()).then_some((i, members, (1 << done) - 1))
    })
}

/// What is left of the set the character stands at; nothing outside one.
pub fn left_of_set(line: &Line, active: bool, stage: u8) -> Vec<usize> {
    let Some((_, members, done)) = open_set(line, active, usize::from(stage)) else {
        return Vec::new();
    };
    members
        .iter()
        .enumerate()
        .filter(|(k, _)| done & (1 << k) == 0)
        .map(|(_, m)| *m)
        .collect()
}

/// The steps that may come next, the first of a set's first.
pub fn open(line: &Line, active: bool, stage: u8) -> Vec<usize> {
    if !active {
        return std::iter::once(0)
            .chain(OPENINGS.iter().filter(|at| of(line, at)).map(|at| at.2))
            .collect();
    }
    let set = left_of_set(line, active, stage);
    if !set.is_empty() {
        return set;
    }
    let stage = usize::from(stage);
    if stage >= SET_STAGE {
        return Vec::new();
    }
    let next = after(line, stage);
    let other = line
        .fork()
        .filter(|f| next == Some(f.at))
        .map(|_| FORK_STAGE);
    next.into_iter().chain(other).collect()
}

/// The stage to save when step `done` has just been carried out.
pub fn stage_after(line: &Line, active: bool, stage: u8, done: usize) -> Option<u8> {
    let code = match open_set(line, active, usize::from(stage)) {
        Some((i, members, before)) => {
            let k = members.iter().position(|m| *m == done)?;
            let all = before | 1 << k;
            let first = all.trailing_ones() as usize;
            if all == (1 << first) - 1 {
                // As the old order had it.
                members[first - 1]
            } else {
                SET_STAGE + SET_SPAN * i + all
            }
        }
        None => done,
    };
    u8::try_from(code).ok()
}

/// The key items handing in step `done` takes: a set hands over all of its
/// members' together, when nothing of it is left.
pub fn takes(line: &Line, active: bool, stage: u8, done: usize) -> Vec<KeyItem> {
    let of = |i: usize| line.step(i).map_or(&[][..], |s| s.take).iter().copied();
    match open_set(line, active, usize::from(stage)) {
        Some((_, members, before)) if members.contains(&done) => {
            let left = ((1 << members.len()) - 1) & !before;
            if left.count_ones() > 1 {
                return Vec::new();
            }
            members.iter().flat_map(|m| of(*m)).collect()
        }
        _ => of(done).collect(),
    }
}

/// Whether step `i` is another first step of its rank.
pub fn opening(line: &Line, i: usize) -> bool {
    OPENINGS.iter().any(|at| of(line, at) && at.2 == i)
}

/// Whether step `i` is the last one of its rank.
pub fn ends(line: &Line, i: usize) -> bool {
    i + 1 == line.steps.len() || ENDS.iter().any(|at| of(line, at) && at.2 == i)
}

/// The area a character must come from for the arrival step `i`, if it
/// matters.
pub fn from(line: &Line, i: usize) -> Option<u16> {
    FROM.iter()
        .find(|(at, _)| of(line, at) && at.2 == i)
        .map(|(_, zone)| *zone)
}

/// The steps a new character does, in order (the first choice where there is
/// one): what the checks and tools walk through.
pub fn walk(line: &Line) -> Vec<usize> {
    let mut steps = vec![0];
    let mut stage = 0;
    while let Some(next) = open(line, true, stage).first().copied() {
        steps.push(next);
        if ends(line, next) || steps.len() > 255 {
            break;
        }
        let Some(s) = stage_after(line, true, stage, next) else {
            break;
        };
        stage = s;
    }
    steps
}
