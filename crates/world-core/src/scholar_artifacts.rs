//! Scholar earned artifacts. Item identities, levels and printed stats are
//! native (`scholar_gear`). The routes are an authored offline policy reusing
//! the same verified placements as the Bard routes (Palborough/Giddeus
//! coffers, Demon Knight and Lich encounters), bound to a Scholar main job.
//! The era set has no weapon, so the Weapon piece is never claimable. The
//! original Scholar AF quests stay in the full-program inventory. Scholar
//! stays gated.
use crate::{
    artifact_chains::{Live, Piece},
    bard_artifacts,
    inventory::{Bag, Item},
    jobs::{Career, Job},
    scholar::State as Runtime,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub piece: Piece,
    pub item: Item,
    pub level: u8,
}

/// The piece's Scholar item and native level; `None` for the absent weapon.
/// Area, actor, source name and key are the shared verified placement.
pub fn step(piece: Piece) -> Option<Step> {
    let gear = crate::scholar_gear::artifact(piece)?;
    Some(Step {
        piece,
        item: gear.item,
        level: gear.level,
    })
}
/// The shared verified placement row (area, actor, source, key).
pub fn placement(piece: Piece) -> &'static bard_artifacts::Step {
    bard_artifacts::step(piece)
}

pub fn blocker(career: Career, bag: Bag, rt: Runtime, piece: Piece) -> Option<&'static str> {
    let Some(row) = step(piece) else {
        return Some("Scholar has no era artifact weapon");
    };
    if rt.artifact_claimed(piece) {
        return Some("This Scholar artifact is already earned");
    }
    if !crate::campaign::nation_play(career.campaign())
        || career.main() != Some(Job::Scholar)
        || !career.equipment_enabled()
    {
        return Some("Scholar artifacts require their own campaign main job");
    }
    if crate::melee_skills::career_level(career) < row.level {
        return Some("Main job level is below this Scholar artifact");
    }
    if !bag.expanded() {
        return Some("Scholar artifacts require the expanded campaign inventory");
    }
    if bag.count(row.item) != 0 {
        return Some("This Scholar artifact is already owned");
    }
    if placement(piece).key.is_some_and(|key| bag.count(key) == 0) {
        return Some("Bring the authored coffer's chest key");
    }
    None
}

/// The live route evidence must be the shared verified placement.
pub fn live_blocker(piece: Piece, live: Live<'_>) -> Option<&'static str> {
    bard_artifacts::live_blocker(placement(piece), live)
        .map(|_| "The authored Scholar artifact source is absent or unearned")
}

pub fn claim(
    career: Career,
    bag: &mut Bag,
    rt: &mut Runtime,
    piece: Piece,
    live: Live<'_>,
) -> Result<Option<Item>, String> {
    let Some(row) = step(piece) else {
        return Ok(None);
    };
    if rt.artifact_claimed(piece) {
        return Ok(None);
    }
    if let Some(reason) = blocker(career, *bag, *rt, piece).or_else(|| live_blocker(piece, live)) {
        return Err(reason.into());
    }
    let mut next_bag = *bag;
    if placement(piece)
        .key
        .is_some_and(|key| !next_bag.remove(key, 1))
    {
        return Err("Bring the authored coffer's chest key".into());
    }
    if !next_bag.add(row.item, 1) {
        return Err("No inventory space for this Scholar artifact".into());
    }
    let mut next = *rt;
    if !next.claim_artifact(piece) {
        return Ok(None);
    }
    next.validate()?;
    *bag = next_bag;
    *rt = next;
    Ok(Some(row.item))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artifact_chains::route_for;
    #[test]
    fn scholar_artifact_routes_reuse_the_shared_placements_with_native_levels() {
        for piece in Piece::EVERY {
            assert_eq!(placement(piece).piece, piece);
            assert_eq!(route_for(piece), route_for(placement(piece).piece));
        }
        assert_eq!(
            Piece::EVERY.map(|p| step(p).map(|s| s.level)),
            [None, Some(60), Some(58), Some(52), Some(56), Some(54)],
            "native Scholar AF levels; no era weapon"
        );
        let mut rt = Runtime::default();
        assert!(rt.claim_artifact(Piece::Head));
        assert!(!rt.claim_artifact(Piece::Head));
        assert_eq!(Runtime::decode(&rt.encode().unwrap()).unwrap(), rt);
        let mut bad = rt.encode().unwrap();
        bad[38] |= 1 << Piece::Weapon as u8;
        assert!(Runtime::decode(&bad).is_err(), "no weapon bit");
        bad[38] = 1;
        assert!(Runtime::decode(&bad).is_err());
    }
}
