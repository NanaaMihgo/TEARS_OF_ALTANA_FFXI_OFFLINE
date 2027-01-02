//! Ordinary host-owned Dark Knight reward and merit actions.
use super::*;
use crate::{
    artifact_chains::{Live, Piece, Route},
    dark_knight_rewards::{self, Merit},
};

impl State {
    pub fn dark_knight_merit_blocker(&self, row: Merit) -> Option<&'static str> {
        self.merit_station_blocker().or_else(|| {
            if self.career.main() != Some(crate::jobs::Job::DarkKnight)
                || crate::melee_skills::career_level(self.career) < crate::merits::LEVEL
            {
                Some("Dark Knight merits require an earned level 75 main Dark Knight")
            } else if self.dark_knight_rewards.rank(row) >= dark_knight_rewards::MERIT_RANK_CAP
                || self.dark_knight_rewards.spent() >= dark_knight_rewards::MERIT_TOTAL_CAP
            {
                Some("Dark Knight Group-2 merit category is full")
            } else if self.merits.points() == 0 {
                Some("Not enough merit points")
            } else {
                None
            }
        })
    }
    pub fn dark_knight_merit_respec_blocker(&self) -> Option<&'static str> {
        self.merit_station_blocker().or_else(|| {
            if self.career.main() != Some(crate::jobs::Job::DarkKnight)
                || crate::melee_skills::career_level(self.career) < crate::merits::LEVEL
            {
                Some("Dark Knight merits require an earned level 75 main Dark Knight")
            } else if self.dark_knight_rewards.spent() == 0 {
                Some("No Dark Knight merit allocation to refund")
            } else {
                None
            }
        })
    }
    pub fn dark_knight_artifact_blocker(&self, piece: Piece) -> Option<&'static str> {
        self.dark_knight_artifact_blocker_for_round(piece, self.practice)
    }
    pub(super) fn dark_knight_artifact_blocker_for_round(
        &self,
        piece: Piece,
        round: Option<crate::practice::Round>,
    ) -> Option<&'static str> {
        dark_knight_rewards::blocker(self.career, self.inventory, self.dark_knight_rewards, piece)
            .or_else(|| self.lifecycle_with_round(true, false, round))
            .or_else(|| {
                (self.moving
                    || self.magic.casting.is_some()
                    || self.real_magic.cast().is_some()
                    || self.dark_magic.cast().is_some()
                    || self.item_use.busy())
                .then_some("Stop what you are doing first")
            })
            .or_else(|| {
                round
                    .is_some_and(|round| round.active())
                    .then_some("Finish the encounter first")
            })
            .or_else(|| {
                let Some(area) = self.area.as_deref() else {
                    return Some("Visit the authored Dark Knight artifact source");
                };
                match self.dark_knight_artifact_evidence_for_round(
                    area,
                    dark_knight_rewards::step(piece),
                    round,
                ) {
                    Ok(live) => {
                        dark_knight_rewards::live_blocker(dark_knight_rewards::step(piece), live)
                    }
                    Err(reason) => Some(reason),
                }
            })
    }
    pub fn dark_knight_artifact_evidence<'a>(
        &self,
        area: &'a crate::area::Definition,
        step: &dark_knight_rewards::Step,
    ) -> Result<Live<'a>, &'static str> {
        self.dark_knight_artifact_evidence_for_round(area, step, self.practice)
    }
    pub(super) fn dark_knight_artifact_evidence_for_round<'a>(
        &self,
        area: &'a crate::area::Definition,
        step: &dark_knight_rewards::Step,
        round: Option<crate::practice::Round>,
    ) -> Result<Live<'a>, &'static str> {
        if area.binding().area_ordinal != step.area {
            return Err("This piece is not earned in this area");
        }
        if step.route == Route::Encounter {
            return Ok(Live::Encounter {
                area,
                round: round.ok_or("Win the authored Dark Knight artifact encounter first")?,
            });
        }
        let actor = area
            .actor(step.actor)
            .ok_or("The authored Dark Knight artifact source is absent")?;
        if actor.home.distance_squared(self.player.position) > Self::ARTIFACT_REACH.powi(2)
            || self
                .collision
                .segment_hit(actor.home + Vec3::Y, self.player.position + Vec3::Y)
                .is_some()
        {
            return Err("Approach the authored Dark Knight artifact source");
        }
        Ok(if step.route == Route::Coffer {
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

/// Called by both ordinary interaction and the actual won-round reward path.
/// Publishing the candidate state keeps reward/item/key changes atomic.
pub(super) fn claim_dark_knight_artifacts(
    state: &mut State,
    encounters_only: bool,
) -> Result<bool, String> {
    let round = state.practice;
    claim_dark_knight_artifacts_for_round(state, encounters_only, round)
}
pub(super) fn claim_dark_knight_artifacts_for_round(
    state: &mut State,
    encounters_only: bool,
    round: Option<crate::practice::Round>,
) -> Result<bool, String> {
    if state.career.main() != Some(crate::jobs::Job::DarkKnight) {
        return Ok(false);
    }
    for piece in Piece::EVERY {
        let step = dark_knight_rewards::step(piece);
        if (encounters_only && step.route != Route::Encounter)
            || state
                .dark_knight_artifact_blocker_for_round(piece, round)
                .is_some()
        {
            continue;
        }
        let Some(area) = state.area.clone() else {
            continue;
        };
        let Ok(live) = state.dark_knight_artifact_evidence_for_round(&area, step, round) else {
            continue;
        };
        let mut next = state.clone();
        let earned = dark_knight_rewards::claim(
            next.career,
            &mut next.inventory,
            &mut next.dark_knight_rewards,
            piece,
            live,
        )?;
        if let Some(item) = earned {
            next.battle.push(
                next.clock.ticks(),
                crate::battle::Kind::AreaEquipmentClaimed {
                    giver: step.actor,
                    item,
                },
            );
            *state = next;
            return Ok(true);
        }
    }
    Ok(false)
}

impl Authority {
    pub(super) fn claim_live_dark_knight_artifact(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO {
            return Ok(false);
        }
        claim_dark_knight_artifacts(&mut self.state, false)
    }
    pub(super) fn spend_dark_knight_merit(&mut self, row: Merit) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.dark_knight_merit_blocker(row).is_some() {
            return Ok(false);
        }
        let mut pool = self.state.merits;
        let mut rewards = self.state.dark_knight_rewards;
        let accepted = rewards.spend(self.state.career, &mut pool, row)?;
        self.state.merits = pool;
        self.state.dark_knight_rewards = rewards;
        Ok(accepted)
    }
    pub(super) fn respec_dark_knight_merits(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.dark_knight_merit_respec_blocker().is_some() {
            return Ok(false);
        }
        let mut pool = self.state.merits;
        let mut rewards = self.state.dark_knight_rewards;
        let refunded = rewards.respec(self.state.career, &mut pool)?;
        self.state.merits = pool;
        self.state.dark_knight_rewards = rewards;
        self.state.dark_knight.reconcile(
            self.state.career,
            self.state.health.hp > 0,
            rewards.merits(),
        );
        Ok(refunded > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        area::{Actor, Binding, Definition},
        campaign::Campaign,
        jobs::{Career, Job},
        journey::Journey,
    };

    fn host(piece: Piece, level: u8) -> Authority {
        let row = dark_knight_rewards::step(piece);
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|entry| entry.area == row.area)
            .unwrap()
            .scene;
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: row.area,
                    entity_slot: 21,
                    entity_source: 31,
                    area_source: 41,
                },
                vec![Actor {
                    id: row.actor,
                    source_row: 1,
                    name: row.source.clone(),
                    home: Vec3::new(0., 0., 2.),
                    radius: 0.3,
                    height: 1.8,
                    role: row.route.role(),
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut h = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            scene,
            area,
        )
        .unwrap();
        let mut career =
            Career::start_campaign_encounters(Job::DarkKnight, Campaign::SanDoria).unwrap();
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(15)
                    .unwrap(),
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        for unlock in [
            Career::unlock_first_limit_break,
            Career::unlock_mountains,
            Career::unlock_crests,
            Career::unlock_clouds,
            Career::unlock_stars,
        ] {
            unlock(&mut career).unwrap();
        }
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(level)
                    .unwrap()
                    .saturating_sub(career.xp_of(Job::DarkKnight)),
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        h.state.career = career;
        h.state.health.hp = crate::resources::caps(career).hp;
        h.state
            .inventory
            .enable_loadout(career, Journey::Available)
            .unwrap();
        h
    }
    fn send(h: &mut Authority, command: Command) -> bool {
        h.request(Request {
            sequence: h.next_sequence(),
            command,
        })
        .unwrap()
    }
    #[test]
    fn dark_knight_artifact_is_earned_by_real_interaction_and_preserved_on_repeat() {
        let mut h = host(Piece::Weapon, 60);
        assert!(send(&mut h, Command::Interact));
        assert!(h.state.dark_knight_rewards.claimed(Piece::Weapon));
        assert_eq!(
            h.state
                .inventory
                .count(dark_knight_rewards::step(Piece::Weapon).item),
            1
        );
        send(&mut h, Command::Interact);
        assert_eq!(
            h.state
                .inventory
                .count(dark_knight_rewards::step(Piece::Weapon).item),
            1
        );
        assert_eq!(h.state.dark_knight_rewards.count(), 1);
        // A different area's actual round cannot satisfy the encounter route.
        assert!(!claim_dark_knight_artifacts(&mut h.state, true).unwrap());
    }
    #[test]
    fn dark_knight_artifact_real_coffer_interaction_consumes_one_key_atomically() {
        let sword_host = host(Piece::Weapon, 60);
        let mut rewards = sword_host.state.dark_knight_rewards;
        let mut bag = sword_host.state.inventory;
        let area = sword_host.state.area.clone().unwrap();
        dark_knight_rewards::claim(
            sword_host.state.career,
            &mut bag,
            &mut rewards,
            Piece::Weapon,
            Live::Quest {
                area: &area,
                actor: dark_knight_rewards::step(Piece::Weapon).actor,
            },
        )
        .unwrap();
        let mut h = host(Piece::Head, 60);
        h.state.dark_knight_rewards = rewards;
        h.state.inventory = bag;
        assert!(h.state.dark_knight_artifact_blocker(Piece::Head).is_some());
        h.state
            .inventory
            .add(crate::inventory::Item::PalboroughChestKey, 1);
        assert!(send(&mut h, Command::Interact));
        assert_eq!(
            h.state
                .inventory
                .count(crate::inventory::Item::PalboroughChestKey),
            0
        );
        assert!(h.state.dark_knight_rewards.claimed(Piece::Head));
        assert_eq!(
            h.state
                .inventory
                .count(dark_knight_rewards::step(Piece::Head).item),
            1
        );
    }
}
