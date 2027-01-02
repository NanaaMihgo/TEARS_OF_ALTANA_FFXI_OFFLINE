//! Additional job rows use wide UI identities; command wire tags remain stable.
use super::*;
use world_core::{dark_knight as dk, dark_knight_rewards as rewards, dark_magic};

pub(super) fn menu_command(id: u16) -> Option<Command> {
    if let Some(command) = super::ranger::menu_command(id) {
        return Some(command);
    }
    if let Some(command) = super::samurai::menu_command(id) {
        return Some(command);
    }
    if let Some(a) = dk::Ability::EVERY.into_iter().find(|a| a.menu_id() == id) {
        return Some(Command::UseDarkKnightAbility(a));
    }
    if let Some(m) = rewards::Merit::EVERY
        .into_iter()
        .find(|m| 309 + *m as u16 == id)
    {
        return Some(Command::SpendDarkKnightMerit(m));
    }
    if id == 314 {
        return Some(Command::RespecDarkKnightMerits);
    }
    dark_magic::Spell::EVERY
        .into_iter()
        .find(|s| 599 + *s as u16 == id)
        .map(Command::BuyDarkScroll)
}
impl PlayState {
    pub(super) fn dark_knight_rows_available(&self) -> bool {
        self.career.main() == Some(world_core::jobs::Job::DarkKnight)
            || self.career.support().selected() == Some(world_core::jobs::Job::DarkKnight)
    }
    pub(super) fn dark_knight_ability_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if !self.dark_knight_rows_available() {
            return Vec::new();
        }
        dk::Ability::EVERY.into_iter().map(|a| ui::game::AbilityChoice {
            id: a.menu_id(), label:a.label().into(),
            blocker: if self.online() { self.dark_knight_ability_blocker(a).map(str::to_owned) } else { Some("Connection unavailable".into()) },
            cancel_blocker:Some("Effect ends on expiry or loss of eligibility".into()),
            details:vec![format!("Level {} | Ready in {}s | Active {}s",a.definition().level,self.dark_knight.recast(a).div_ceil(60),self.dark_knight.remaining(a).div_ceil(60)),
                "Authored offline Dark Knight toolkit; paid timers survive travel and job changes".into()],
        }).collect()
    }
    pub(super) fn dark_knight_reward_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if self.career.main() != Some(world_core::jobs::Job::DarkKnight) {
            return Vec::new();
        }
        let mut rows: Vec<_> = rewards::Merit::EVERY
            .into_iter()
            .map(|m| ui::game::AbilityChoice {
                id: 309 + m as u16,
                label: format!("{} {}/5", m.label(), self.dark_knight_rewards.rank(m)),
                blocker: if self.online() {
                    self.dark_knight_merit_blocker(m).map(str::to_owned)
                } else {
                    Some("Connection unavailable".into())
                },
                cancel_blocker: Some("Use Respec Dark Knight merits".into()),
                details: vec![format!(
                    "Earned level 75 | Group 2 {}/10 | Unspent {}",
                    self.dark_knight_rewards.spent(),
                    self.merits.points()
                )],
            })
            .collect();
        if self.dark_knight_rewards.spent() > 0 {
            rows.push(ui::game::AbilityChoice {
                id: 314,
                label: "Respec Dark Knight merits".into(),
                details: vec!["Refunds earned allocations up to the shared carry limit".into()],
                blocker: if self.online() {
                    self.dark_knight_merit_respec_blocker().map(str::to_owned)
                } else {
                    Some("Connection unavailable".into())
                },
                cancel_blocker: None,
            });
        }
        rows.extend(
            dark_magic::Spell::EVERY
                .into_iter()
                .map(|s| ui::game::AbilityChoice {
                    id: 599 + s as u16,
                    label: format!("Buy {} scroll", s.label()),
                    details: vec![
                        format!(
                            "Endracion | {} gil | DRK {}",
                            s.definition().price,
                            s.definition().level
                        ),
                        "Learn and cast in Career / Magic".into(),
                    ],
                    blocker: if self.online() {
                        self.dark_magic_buy_blocker(s).map(str::to_owned)
                    } else {
                        Some("Connection unavailable".into())
                    },
                    cancel_blocker: None,
                }),
        );
        rows
    }
}
