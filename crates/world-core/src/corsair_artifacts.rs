//! Corsair earned artifacts. Item identities, levels and printed stats are
//! native (`corsair_gear`). The routes are an authored offline policy reusing the
//! same verified placements as the Bard routes (Endracion quest,
//! Palborough/Giddeus coffers, Demon Knight and Lich encounters), bound to a
//! Corsair main job. The original Corsair AF quests stay in the
//! full-program inventory. Corsair stays gated.
use crate::{
    artifact_chains::{Live, Piece},
    bard_artifacts,
    corsair_rolls::Runtime,
    inventory::{Bag, Item},
    jobs::{Career, Job},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub piece: Piece,
    pub item: Item,
    pub level: u8,
}

/// The piece's Corsair item and native level; area, actor, source name and key
/// are the shared verified placement of the same piece.
pub fn step(piece: Piece) -> Step {
    let gear = crate::corsair_gear::artifact(piece);
    Step {
        piece,
        item: gear.item,
        level: gear.level,
    }
}
/// The shared verified placement row (area, actor, source, key).
pub fn placement(piece: Piece) -> &'static bard_artifacts::Step {
    bard_artifacts::step(piece)
}

pub fn blocker(career: Career, bag: Bag, rt: Runtime, piece: Piece) -> Option<&'static str> {
    let row = step(piece);
    if rt.artifact_claimed(piece) {
        return Some("This Corsair artifact is already earned");
    }
    if !crate::campaign::nation_play(career.campaign())
        || career.main() != Some(Job::Corsair)
        || !career.equipment_enabled()
    {
        return Some("Corsair artifacts require their own campaign main job");
    }
    if crate::melee_skills::career_level(career) < row.level {
        return Some("Main job level is below this Corsair artifact");
    }
    if !bag.expanded() {
        return Some("Corsair artifacts require the expanded campaign inventory");
    }
    if bag.count(row.item) != 0 {
        return Some("This Corsair artifact is already owned");
    }
    if placement(piece).key.is_some_and(|key| bag.count(key) == 0) {
        return Some("Bring the authored coffer's chest key");
    }
    None
}

/// The live route evidence must be the shared verified placement.
pub fn live_blocker(piece: Piece, live: Live<'_>) -> Option<&'static str> {
    bard_artifacts::live_blocker(placement(piece), live)
        .map(|_| "The authored Corsair artifact source is absent or unearned")
}

pub fn claim(
    career: Career,
    bag: &mut Bag,
    rt: &mut Runtime,
    piece: Piece,
    live: Live<'_>,
) -> Result<Option<Item>, String> {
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
    if !next_bag.add(step(piece).item, 1) {
        return Err("No inventory space for this Corsair artifact".into());
    }
    let mut next = *rt;
    if !next.claim_artifact(piece) {
        return Ok(None);
    }
    next.validate()?;
    *bag = next_bag;
    *rt = next;
    Ok(Some(step(piece).item))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artifact_chains::route_for;
    #[test]
    fn corsair_artifact_routes_reuse_the_shared_placements_with_native_levels() {
        for piece in Piece::EVERY {
            assert_eq!(placement(piece).piece, piece);
            assert_eq!(route_for(piece), route_for(placement(piece).piece));
        }
        assert_eq!(
            Piece::EVERY.map(|p| step(p).level),
            [40, 60, 58, 54, 52, 56],
            "native Corsair AF levels"
        );
        let mut rt = Runtime::default();
        assert!(rt.claim_artifact(Piece::Head));
        assert!(!rt.claim_artifact(Piece::Head));
        assert_eq!(Runtime::decode(&rt.encode().unwrap()).unwrap(), rt);
        let mut bad = rt.encode().unwrap();
        bad[37] = 1;
        assert!(Runtime::decode(&bad).is_err());
    }
}
