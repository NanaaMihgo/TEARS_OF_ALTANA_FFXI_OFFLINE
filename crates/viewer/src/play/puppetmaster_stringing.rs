//! Reads the independent earned Stringing receipt; queries never grant progress.
use super::*;
use world_core::{
    inventory::Item,
    puppetmaster_stringing::{Action, Stage, COMMISSION_GIL, STUDY_POINTS},
};

pub(super) fn menu_command(id: u16) -> Option<Command> {
    match id {
        1510 => Some(Command::PuppetmasterStringing(Action::Adopt)),
        1511 => Some(Command::PuppetmasterStringing(Action::Commission)),
        1512 => Some(Command::PuppetmasterStringing(Action::Report)),
        _ => None,
    }
}

impl PlayState {
    pub(super) fn puppetmaster_stringing_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if !self.puppetmaster_stringing_available && !self.puppetmaster_stringing.adopted() {
            return Vec::new();
        }
        let state: &State = self;
        let field = self.puppetmaster_stringing;
        let carried = self.inventory.count(Item::InfernoClaws);
        let stored = state.storage.count(Item::InfernoClaws);
        let status = match field.stage() {
            Stage::Absent => "Independent study not adopted",
            Stage::Idle => "Adopted; commission the study weapon at Endracion",
            Stage::Studying => "Study in progress; Stringing Pummel remains locked",
            Stage::Ready => "Temporary Stringing: main PUP 75 with Inferno Claws equipped",
            Stage::Learned => "Permanent Stringing: main PUP 75 with legal H2H equipped",
        };
        let commission = if field.issued() && carried == 0 && stored == 0 {
            "Recover lost Inferno Claws"
        } else {
            "Commission Inferno Claws"
        };
        [
            (1510, Action::Adopt, "Adopt independent Stringing study"),
            (1511, Action::Commission, commission),
            (1512, Action::Report, "Inspect Stringing study / learn permanently"),
        ]
        .into_iter()
        .map(|(id, action, label)| ui::game::AbilityChoice {
            id,
            label: label.into(),
            blocker: if self.online() {
                self.puppetmaster_stringing_blocker(action).map(str::to_owned)
            } else {
                Some("Connection unavailable".into())
            },
            cancel_blocker: Some("Paid commissions and earned study are preserved".into()),
            details: vec![
                "Quiet Endracion | Commission: main PUP 75 + starter + 3 AF quests + reported solo trial".into(),
                format!("{} | Study {}/{}", status, field.points(), STUDY_POINTS),
                format!("Inferno Claws: {} carried, {} stored | Commission / recovery {} gil", carried, stored, COMMISSION_GIL),
                "Equip the exact commissioned Inferno Claws; actual paid master WS on XP-eligible enemies earn 1 point".into(),
                "Player skillchain closure totals: level 1 = 2, level 2 = 3, level 3 = 5; one award per actual action".into(),
                format!("At {} points, carry the owned weapon back for inspection; permanent permission preserves the weapon", STUDY_POINTS),
                "Lost weapon recovery resets unfinished study; permanent learning survives recovery, defeat and travel".into(),
                "Earned authored Endracion route; native Nyzul / Zalsuhm / Mythic acquisition remains separate".into(),
                "Independent of H2H Awakening; Stringing grants no Mythic Aftermath".into(),
            ],
        })
        .collect()
    }
}
