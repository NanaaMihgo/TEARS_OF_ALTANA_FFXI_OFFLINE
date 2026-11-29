//! Ordinary host-owned Bard artifact claims over the authored routes in
//! `bard_artifacts`. Claims are staged and atomic; nothing is granted.
use super::*;
use crate::{
    artifact_chains::{route_for, Live, Piece, Route},
    bard_artifacts,
};

impl State {
    fn bard_reward_busy(&self) -> Option<&'static str> {
        (self.moving
            || self.magic.casting.is_some()
            || self.real_magic.cast().is_some()
            || self.dark_magic.cast().is_some()
            || self.item_use.busy()
            || self.projectile.busy()
            || self
                .bard_runtime
                .pending(crate::bard_music::Source::Player)
                .is_some())
        .then_some("Stop what you are doing first")
    }
    pub fn bard_artifact_blocker(&self, piece: Piece) -> Option<&'static str> {
        self.bard_artifact_blocker_for_round(piece, self.practice)
    }
    pub(super) fn bard_artifact_blocker_for_round(
        &self,
        piece: Piece,
        round: Option<crate::practice::Round>,
    ) -> Option<&'static str> {
        if !self.bard_available {
            return Some("This catalog lacks the Bard song policy");
        }
        bard_artifacts::blocker(self.career, self.inventory, self.bard_rewards, piece)
            .or_else(|| self.bard_reward_busy())
            .or_else(|| {
                (self.storage.count(bard_artifacts::step(piece).item) > 0)
                    .then_some("This Bard artifact is already stored")
            })
            .or_else(|| self.lifecycle_with_round(true, false, round))
            .or_else(|| {
                round
                    .is_some_and(|round| round.active())
                    .then_some("Finish the encounter first")
            })
            .or_else(|| {
                let Some(area) = self.area.as_deref() else {
                    return Some("Visit the Bard artifact location");
                };
                match self.bard_artifact_evidence_for_round(
                    area,
                    bard_artifacts::step(piece),
                    round,
                ) {
                    Ok(live) => bard_artifacts::live_blocker(bard_artifacts::step(piece), live),
                    Err(reason) => Some(reason),
                }
            })
    }
    pub(super) fn bard_artifact_evidence_for_round<'a>(
        &self,
        area: &'a crate::area::Definition,
        step: &bard_artifacts::Step,
        round: Option<crate::practice::Round>,
    ) -> Result<Live<'a>, &'static str> {
        if area.binding().area_ordinal != step.area {
            return Err("This piece is not earned in this area");
        }
        let route = route_for(step.piece);
        if route == Route::Encounter {
            return Ok(Live::Encounter {
                area,
                round: round.ok_or("Win the authored Bard artifact encounter first")?,
            });
        }
        let actor = area
            .actor(step.actor)
            .ok_or("The Bard artifact location is absent")?;
        if actor.home.distance_squared(self.player.position) > Self::ARTIFACT_REACH.powi(2)
            || self
                .collision
                .segment_hit(actor.home + Vec3::Y, self.player.position + Vec3::Y)
                .is_some()
        {
            return Err("Approach the Bard artifact location");
        }
        Ok(if route == Route::Coffer {
            Live::Coffer {
                area,
                actor: actor.id,
            }
        } else {
            Live::Quest {
                area,
                actor: actor.id,
            }
        })
    }
}

/// Called by ordinary interaction, the explicit claim command and the
/// actual won-round reward path.
fn claim_one_for_round(
    state: &mut State,
    piece: Piece,
    round: Option<crate::practice::Round>,
) -> Result<bool, String> {
    if state
        .bard_artifact_blocker_for_round(piece, round)
        .is_some()
    {
        return Ok(false);
    }
    let Some(area) = state.area.clone() else {
        return Ok(false);
    };
    let row = bard_artifacts::step(piece);
    let Ok(live) = state.bard_artifact_evidence_for_round(&area, row, round) else {
        return Ok(false);
    };
    let mut next = state.clone();
    let earned = bard_artifacts::claim(
        next.career,
        &mut next.inventory,
        &mut next.bard_rewards,
        piece,
        live,
    )?;
    if let Some(item) = earned {
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::AreaEquipmentClaimed {
                giver: row.actor,
                item,
            },
        );
        *state = next;
        return Ok(true);
    }
    Ok(false)
}

pub(super) fn claim_bard_artifacts_for_round(
    state: &mut State,
    encounters_only: bool,
    round: Option<crate::practice::Round>,
) -> Result<bool, String> {
    if state.career.main() != Some(crate::jobs::Job::Bard) || !state.bard_available {
        return Ok(false);
    }
    for piece in Piece::EVERY {
        if (!encounters_only || route_for(piece) == Route::Encounter)
            && claim_one_for_round(state, piece, round)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

impl Authority {
    pub(super) fn claim_bard_artifact(&mut self, piece: Piece) -> Result<bool, String> {
        if self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let round = self.state.practice;
        claim_one_for_round(&mut self.state, piece, round)
    }
    pub(super) fn claim_live_bard_artifact(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let round = self.state.practice;
        claim_bard_artifacts_for_round(&mut self.state, false, round)
    }
}
