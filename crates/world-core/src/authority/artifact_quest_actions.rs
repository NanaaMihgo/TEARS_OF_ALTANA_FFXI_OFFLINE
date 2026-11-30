//! Advanced jobs' artifact pieces earned by their original quests
//! (`crate::quest_log`, a quest of several steps with an `artifact` row
//! naming a job from Paladin to Scholar).
//!
//! ENGINE-AUTHORED: the piece is the engine's own for that job (each job's
//! gear module), not the original quest's reward item. Every job's set keeps
//! its own record and its authored route; this is the one other way a piece
//! is earned. It keeps the gates the authored routes share (the job as the
//! campaign's main job, the piece's level, the expanded inventory, once
//! only, and the weapon first where the job's record asks it) and replaces
//! only the authored route's place and chest key: the quest's last step is
//! the evidence.

use super::State;
use crate::{artifact_chains::Piece, inventory::Item, jobs::Job};

/// The item and level of `piece` in `job`'s set; `None` for a job without
/// a set of its own here or a piece its set lacks (Scholar has no weapon).
pub(super) fn piece(job: Job, piece: Piece) -> Option<(Item, u8)> {
    Some(match job {
        Job::Paladin => {
            let r = crate::paladin_rewards::step(piece);
            (r.item, r.level)
        }
        Job::DarkKnight => {
            let r = crate::dark_knight_rewards::step(piece);
            (r.item, r.level)
        }
        Job::Ranger => {
            let r = crate::ranger_rewards::step(piece);
            (r.item, r.level)
        }
        Job::Samurai => {
            let r = crate::samurai_rewards::step(piece);
            (r.item, r.level)
        }
        Job::Beastmaster => {
            let r = crate::beastmaster_gear::step(piece);
            (r.item, r.level)
        }
        Job::Dragoon => {
            let r = crate::dragoon_gear::step(piece);
            (r.item, r.level)
        }
        Job::Summoner => {
            let r = crate::summoner_gear::step(piece);
            (r.item, r.level)
        }
        Job::Puppetmaster => {
            let r = crate::puppetmaster_gear::step(piece);
            (r.item, r.level)
        }
        Job::Bard => {
            let r = crate::bard_artifacts::step(piece);
            (r.item, r.level)
        }
        Job::Ninja => {
            let r = crate::ninja_artifacts::step(piece);
            (r.item, r.level)
        }
        Job::BlueMage => {
            let r = crate::blue_artifacts::step(piece);
            (r.item, r.level)
        }
        Job::Corsair => {
            let r = crate::corsair_artifacts::step(piece);
            (r.item, r.level)
        }
        Job::Dancer => {
            let r = crate::dancer_artifacts::step(piece);
            (r.item, r.level)
        }
        Job::Scholar => {
            let r = crate::scholar_artifacts::step(piece)?;
            (r.item, r.level)
        }
        _ => return None,
    })
}

/// Whether `job`'s record holds `piece` as earned.
pub(super) fn claimed(state: &State, job: Job, piece: Piece) -> bool {
    match job {
        Job::Paladin => state.paladin_rewards.claimed(piece),
        Job::DarkKnight => state.dark_knight_rewards.claimed(piece),
        Job::Ranger => state.ranger_rewards.claimed(piece),
        Job::Samurai => state.samurai_rewards.claimed(piece),
        Job::Beastmaster => state.beastmaster_rewards.claimed(piece),
        Job::Dragoon => state.dragoon_rewards.claimed(piece),
        Job::Summoner => state.summoner_rewards.claimed(piece),
        Job::Puppetmaster => state.puppetmaster_rewards.claimed(piece),
        Job::Bard => state.bard_rewards.claimed(piece),
        Job::Ninja => state.ninja_runtime.artifact_claimed(piece),
        Job::BlueMage => state.blue_book.artifact_claimed(piece),
        Job::Corsair => state.corsair_roll.artifact_claimed(piece),
        Job::Dancer => state.dancer_state.artifact_claimed(piece),
        Job::Scholar => state.scholar_state.artifact_claimed(piece),
        _ => false,
    }
}

/// Marks `piece` earned in `job`'s record; `false` when the record refuses
/// (out of its order).
fn mark(state: &mut State, job: Job, piece: Piece) -> bool {
    match job {
        Job::Paladin => state.paladin_rewards.earn_by_quest(piece),
        Job::DarkKnight => state.dark_knight_rewards.earn_by_quest(piece),
        Job::Ranger => state.ranger_rewards.earn_by_quest(piece),
        Job::Samurai => state.samurai_rewards.earn_by_quest(piece),
        Job::Beastmaster => state.beastmaster_rewards.claim(piece),
        Job::Dragoon => state.dragoon_rewards.claim(piece),
        Job::Summoner => state.summoner_rewards.claim(piece),
        Job::Puppetmaster => state.puppetmaster_rewards.earn_by_quest(piece),
        Job::Bard => state.bard_rewards.claim(piece),
        Job::Ninja => state.ninja_runtime.claim_artifact(piece),
        Job::BlueMage => state.blue_book.claim_artifact(piece),
        Job::Corsair => state.corsair_roll.claim_artifact(piece),
        Job::Dancer => state.dancer_state.claim_artifact(piece),
        Job::Scholar => state.scholar_state.claim_artifact(piece),
        _ => false,
    }
}

/// Why `piece` of `job`'s set cannot be earned by its quest now.
pub(super) fn blocker(state: &State, job: Job, part: Piece) -> Option<&'static str> {
    let Some((item, level)) = piece(job, part) else {
        return Some("This job's set has no such artifact piece");
    };
    if claimed(state, job, part) {
        return Some("This artifact piece is already earned");
    }
    let career = state.career;
    if !crate::campaign::nation_play(career.campaign())
        || career.main() != Some(job)
        || !career.equipment_enabled()
    {
        return Some("Artifact pieces require their own campaign main job");
    }
    if crate::melee_skills::career_level(career) < level {
        return Some("Main job level is below this artifact piece");
    }
    if !state.inventory.expanded() {
        return Some("Artifact pieces require the expanded campaign inventory");
    }
    if state.inventory.count(item) != 0 {
        return Some("This artifact piece is already owned");
    }
    let mut trial = state.clone();
    if !mark(&mut trial, job, part) {
        return Some("Earn the earlier pieces of this job's artifact set first");
    }
    None
}

/// Hands `piece` out and marks it; `Ok(None)` when it is already earned.
pub(super) fn claim(
    state: &mut State,
    job: Job,
    part: Piece,
) -> Result<Option<Item>, &'static str> {
    if claimed(state, job, part) {
        return Ok(None);
    }
    if let Some(reason) = blocker(state, job, part) {
        return Err(reason);
    }
    let (item, _) = piece(job, part).ok_or("This job's set has no such artifact piece")?;
    let mut next = state.clone();
    if !next.inventory.add(item, 1) {
        return Err("No inventory space for the earned artifact piece");
    }
    if !mark(&mut next, job, part) {
        return Err("Earn the earlier pieces of this job's artifact set first");
    }
    *state = next;
    Ok(Some(item))
}
