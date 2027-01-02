//! Ordinary Ranger rows project host-owned prerequisites, costs and paid clocks.
use super::*;
use world_core::{ranger as rng, ranger_rewards as rewards};

pub(super) fn menu_command(id: u16) -> Option<Command> {
    if let Some(ability) = rng::Ability::EVERY.into_iter().find(|a| a.menu_id() == id) {
        return Some(Command::UseRangerAbility(ability));
    }
    if let Some(merit) = rewards::Merit::EVERY
        .into_iter()
        .find(|m| 339 + *m as u16 == id)
    {
        return Some(Command::SpendRangerMerit(merit));
    }
    (id == 344).then_some(Command::RespecRangerMerits)
}

impl PlayState {
    pub(super) fn ranger_rows_available(&self) -> bool {
        self.career.main() == Some(world_core::jobs::Job::Ranger)
            || self.career.support().selected() == Some(world_core::jobs::Job::Ranger)
    }
    pub(super) fn ranger_ability_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if !self.ranger_rows_available() {
            return Vec::new();
        }
        rng::Ability::EVERY.into_iter().map(|a| ui::game::AbilityChoice {
            id: a.menu_id(), label: a.label().into(),
            blocker: if self.online() { self.ranger_ability_blocker(a).map(str::to_owned) }
                else { Some("Connection unavailable".into()) },
            cancel_blocker: Some("Effect ends on expiry or loss of eligibility".into()),
            details: vec![
                format!("Level {} | Ready in {}s | Active {}s", a.definition().level,
                    self.ranger.recast(a).div_ceil(60), self.ranger.remaining(a).div_ceil(60)),
                match a as u8 {
                    1 => "One compatible ranged hit | shared one-hour recovery",
                    2 => "Ranged accuracy bonus for its active duration",
                    3 => "Recover eligible field-shot ammunition once; no free supply",
                    4 => "Reduced ranged enmity; may remain after a ranged attack",
                    5 => "Extra ranged hits use their actual compatible ammunition",
                    6 => "Selected hostile in range and sight; binding follows that enemy",
                    7 => "Conserves compatible ammunition until a successful hit",
                    8 => "Faster, stronger ranged attacks; slower, weaker melee attacks",
                    9 => "Earned merit | next ranged attack gains power and enmity",
                    10 => "Earned merit | next ranged attack generates less enmity",
                    _ => unreachable!("closed Ranger ability catalog"),
                }.into(),
                "Authored offline effects; existing shot and weapon-skill controls remain available".into(),
            ],
        }).collect()
    }
    pub(super) fn ranger_reward_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if self.career.main() != Some(world_core::jobs::Job::Ranger) {
            return Vec::new();
        }
        let mut rows: Vec<_> = rewards::Merit::EVERY
            .into_iter()
            .map(|m| ui::game::AbilityChoice {
                id: 339 + m as u16,
                label: format!("{} {}/5", m.label(), self.ranger_rewards.rank(m)),
                blocker: if self.online() {
                    self.ranger_merit_blocker(m).map(str::to_owned)
                } else {
                    Some("Connection unavailable".into())
                },
                cancel_blocker: Some("Use Respec Ranger merits".into()),
                details: vec![
                    format!(
                        "Earned level 75 | Group 2 {}/10 | Unspent {}",
                        self.ranger_rewards.spent(),
                        self.merits.points()
                    ),
                    "Spend an earned point at the home job station".into(),
                ],
            })
            .collect();
        if self.ranger_rewards.spent() > 0 {
            rows.push(ui::game::AbilityChoice {
                id: 344,
                label: "Respec Ranger merits".into(),
                blocker: if self.online() {
                    self.ranger_merit_respec_blocker().map(str::to_owned)
                } else {
                    Some("Connection unavailable".into())
                },
                cancel_blocker: None,
                details: vec!["Refunds earned allocations up to the shared carry limit".into()],
            });
        }
        rows
    }
    pub(super) fn ranger_artifact_line(&self) -> Option<String> {
        let step = self.ranger_rewards.next()?;
        let readiness = self
            .ranger_artifact_blocker(step.piece)
            .unwrap_or(match step.route {
                world_core::artifact_chains::Route::Encounter => "win the encounter",
                world_core::artifact_chains::Route::Coffer => "E opens the coffer with its key",
                world_core::artifact_chains::Route::Quest => "E at the source",
            });
        let slot = if step.piece == world_core::artifact_chains::Piece::Weapon {
            "RANGE bow"
        } else {
            "armor"
        };
        Some(format!(
            "Artifact {} (Lv{}, {slot}) | {} in area{}: {readiness}",
            step.item.label(),
            step.level,
            step.source,
            step.area
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranger_menu_routes_exact_wide_ids_without_truncation_or_unregistered_actions() {
        for ability in rng::Ability::EVERY {
            assert_eq!(
                menu_command(ability.menu_id()),
                Some(Command::UseRangerAbility(ability))
            );
            assert_eq!(menu_command(ability.menu_id() + 256), None);
        }
        for merit in rewards::Merit::EVERY {
            assert_eq!(
                menu_command(339 + merit as u16),
                Some(Command::SpendRangerMerit(merit))
            );
        }
        assert_eq!(menu_command(344), Some(Command::RespecRangerMerits));
        for id in [0, 329, 345, 255, 256, u16::MAX] {
            assert_eq!(menu_command(id), None);
        }
    }
}
