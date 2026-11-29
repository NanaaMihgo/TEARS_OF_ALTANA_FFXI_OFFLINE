//! Ordinary Samurai rows project host-owned prerequisites, costs and paid clocks.
use super::*;
use world_core::{samurai as sam, samurai_rewards as rewards};

pub(super) fn menu_command(id: u16) -> Option<Command> {
    if let Some(ability) = sam::Ability::EVERY.into_iter().find(|a| a.menu_id() == id) {
        return Some(Command::UseSamuraiAbility(ability));
    }
    if let Some(merit) = rewards::Merit::EVERY
        .into_iter()
        .find(|m| 359 + *m as u16 == id)
    {
        return Some(Command::SpendSamuraiMerit(merit));
    }
    if id == 370 {
        return Some(Command::SelectSamuraiAlly(None));
    }
    if let Some(member) = world_core::party::Member::ALL
        .into_iter()
        .find(|m| 370 + *m as u16 == id)
    {
        return Some(Command::SelectSamuraiAlly(Some(member)));
    }
    (id == 364).then_some(Command::RespecSamuraiMerits)
}

impl PlayState {
    pub(super) fn samurai_rows_available(&self) -> bool {
        self.career.main() == Some(world_core::jobs::Job::Samurai)
            || self.career.support().selected() == Some(world_core::jobs::Job::Samurai)
    }
    pub(super) fn samurai_ability_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if !self.samurai_rows_available() {
            return Vec::new();
        }
        sam::Ability::EVERY
            .into_iter()
            .map(|a| ui::game::AbilityChoice {
                id: a.menu_id(),
                label: a.definition().label.into(),
                blocker: if self.online() {
                    self.samurai_ability_blocker(a).map(str::to_owned)
                } else {
                    Some("Connection unavailable".into())
                },
                cancel_blocker: Some("Effect ends on expiry or loss of eligibility".into()),
                details: vec![
                    format!(
                        "Level {} | Ready in {}s | Active {}s",
                        a.definition().level,
                        self.samurai.recast(a).div_ceil(60),
                        self.samurai.remaining(a).div_ceil(60)
                    ),
                    match a as u8 {
                        1 => "Shared two-hour ability; actual TP fuels subsequent weapon skills",
                        2 => "Party demon defense and intimidation within range and sight",
                        3 => "Anticipates a physical attack; Seigan modifies actual interaction",
                        4 => "Two-handed: strength, accuracy and faster melee; longer magic timing; exclusive with Seigan",
                        5 => "Regenerates TP over paid ticks without an immediate refill",
                        6 => "Two-handed: improves Third Eye; longer magic timing; exclusive with Hasso",
                        7 => "Next weapon skill spends 1000 TP; its damage uses the saved TP",
                        8 => "Earned merit | transfer actual TP to the selected companion",
                        9 => "Earned merit | selected hostile melee impact and interruption",
                        _ => unreachable!("closed Samurai ability catalog"),
                    }
                    .into(),
                    format!(
                        "Shikikoyo ally: {}",
                        self.samurai
                            .ally()
                            .map_or("None", world_core::party_battle::label)
                    ),
                    "Authored offline effects; ordinary weapon-skill controls remain available"
                        .into(),
                ],
            })
            .collect()
    }
    pub(super) fn samurai_ally_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if !self.samurai_rows_available() {
            return Vec::new();
        }
        let mut rows: Vec<_> = world_core::party::Member::ALL
            .into_iter()
            .filter(|m| self.career.party().is_recruited(*m))
            .map(|m| {
                let a = self.party_battle.actor(m);
                ui::game::AbilityChoice {
                    id: 370 + m as u16,
                    label: format!(
                        "Shikikoyo ally: {}{}",
                        world_core::party_battle::label(m),
                        if self.samurai.ally() == Some(m) {
                            " [selected]"
                        } else {
                            ""
                        }
                    ),
                    blocker: if self.online() {
                        self.samurai_ally_blocker(m).map(str::to_owned)
                    } else {
                        Some("Connection unavailable".into())
                    },
                    cancel_blocker: None,
                    details: vec![
                        format!(
                            "HP {} | TP {} / 3000 | {}",
                            a.hp,
                            a.tp,
                            if !self.career.party().is_active(m) {
                                "Bench"
                            } else if !a.placed {
                                "Not placed"
                            } else if a.hp == 0 {
                                "Down"
                            } else {
                                "Living and placed"
                            }
                        ),
                        "Select a real companion in range and sight; then use earned Shikikoyo"
                            .into(),
                        "Selecting an ally spends no TP and preserves the enemy target".into(),
                    ],
                }
            })
            .collect();
        if self.samurai.ally().is_some() {
            rows.push(ui::game::AbilityChoice {
                id: 370,
                label: "Clear Shikikoyo ally".into(),
                blocker: None,
                cancel_blocker: None,
                details: vec!["Keep your enemy target; clear only the companion selection".into()],
            });
        }
        rows
    }
    pub(super) fn samurai_reward_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if self.career.main() != Some(world_core::jobs::Job::Samurai) {
            return Vec::new();
        }
        let mut rows: Vec<_> = rewards::Merit::EVERY
            .into_iter()
            .map(|m| ui::game::AbilityChoice {
                id: 359 + m as u16,
                label: format!("{} {}/5", m.label(), self.samurai_rewards.rank(m)),
                blocker: if self.online() {
                    self.samurai_merit_blocker(m).map(str::to_owned)
                } else {
                    Some("Connection unavailable".into())
                },
                cancel_blocker: Some("Use Respec Samurai merits".into()),
                details: vec![
                    format!(
                        "Earned level75 | Group 2 {}/10 | Unspent {}",
                        self.samurai_rewards.spent(),
                        self.merits.points()
                    ),
                    "Spend an earned point at the home job station".into(),
                ],
            })
            .collect();
        if self.samurai_rewards.spent() > 0 {
            rows.push(ui::game::AbilityChoice {
                id: 364,
                label: "Respec Samurai merits".into(),
                blocker: if self.online() {
                    self.samurai_merit_respec_blocker().map(str::to_owned)
                } else {
                    Some("Connection unavailable".into())
                },
                cancel_blocker: None,
                details: vec!["Refunds earned allocations up to the shared carry limit".into()],
            });
        }
        rows
    }
    pub(super) fn samurai_artifact_line(&self) -> Option<String> {
        let step = self.samurai_rewards.next()?;
        let readiness = self
            .samurai_artifact_blocker(step.piece)
            .unwrap_or(match step.route {
                world_core::artifact_chains::Route::Encounter => "win the encounter",
                world_core::artifact_chains::Route::Coffer => "E opens the coffer with its key",
                world_core::artifact_chains::Route::Quest => "E at the source",
            });
        let slot = if step.piece == world_core::artifact_chains::Piece::Weapon {
            "Main Great Katana"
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
    fn samurai_menu_routes_exact_wide_ids_without_truncation_or_unregistered_actions() {
        for ability in sam::Ability::EVERY {
            assert_eq!(
                menu_command(ability.menu_id()),
                Some(Command::UseSamuraiAbility(ability))
            );
            assert_eq!(menu_command(ability.menu_id() + 256), None);
        }
        for merit in rewards::Merit::EVERY {
            assert_eq!(
                menu_command(359 + merit as u16),
                Some(Command::SpendSamuraiMerit(merit))
            );
        }
        assert_eq!(menu_command(364), Some(Command::RespecSamuraiMerits));
        assert_eq!(menu_command(370), Some(Command::SelectSamuraiAlly(None)));
        for member in world_core::party::Member::ALL {
            assert_eq!(
                menu_command(370 + member as u16),
                Some(Command::SelectSamuraiAlly(Some(member)))
            );
            assert_eq!(menu_command(370 + member as u16 + 256), None);
        }
        assert_eq!(menu_command(377), None);

        for id in [0, 349, 365, 255, 256, u16::MAX] {
            assert_eq!(menu_command(id), None);
        }
    }
}
