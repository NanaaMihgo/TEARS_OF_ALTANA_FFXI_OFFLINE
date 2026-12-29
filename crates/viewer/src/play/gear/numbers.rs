//! The equipment screen's numbers: the host's own rules
//! (`State::combat_sheet`), for what is worn or, while a piece is being
//! chosen, for the character with that piece on (`State::trying_on`).
use super::*;
use world_core::authority::sheet_actions::CombatSheet;

/// What the numbers were worked out for. The time makes an effect that ends
/// or begins show within half a second.
pub(in super::super) type Key = (
    world_core::inventory::Bag,
    world_core::jobs::Career,
    Slot,
    Option<Item>,
    bool,
    u64,
);

#[derive(Clone, Copy, Default)]
pub(in super::super) struct Numbers {
    /// HP, MP and the attributes: own and added.
    pub own: [(u16, i32); 9],
    shown: Option<CombatSheet>,
    /// As worn now, while another piece is tried on.
    worn: Option<CombatSheet>,
}
impl Numbers {
    pub(super) fn attack(&self) -> Option<u16> {
        self.shown.map(|s| s.attack)
    }
    pub(super) fn defense(&self) -> Option<u16> {
        self.shown.map(|s| s.defense)
    }
    pub(super) fn combat(&self) -> Vec<(&'static str, i32, i32)> {
        let Some(now) = self.shown else {
            return Vec::new();
        };
        let rows = |s: CombatSheet| {
            let (attack, accuracy) = s.ranged.unwrap_or_default();
            [s.attack, s.defense, attack, s.accuracy, accuracy, s.evasion]
        };
        const LABELS: [&str; 6] = [
            "Attack",
            "Defense",
            "Ranged Atk.",
            "Accuracy",
            "Ranged Acc.",
            "Evasion",
        ];
        let (now, worn) = (rows(now), rows(self.worn.unwrap_or(now)));
        (0..LABELS.len())
            .map(|i| {
                let value = i32::from(now[i]);
                (LABELS[i], value, value - i32::from(worn[i]))
            })
            .collect()
    }
    pub(super) fn resists(&self) -> Vec<(i32, i32)> {
        let Some(now) = self.shown else {
            return Vec::new();
        };
        let worn = self.worn.unwrap_or(now);
        now.resistance
            .into_iter()
            .zip(worn.resistance)
            .map(|(n, w)| (n, n - w))
            .collect()
    }
}

impl PlayState {
    pub(super) fn gear_numbers(&self) -> Numbers {
        if self.companion_gear.is_some() || self.career.main().is_none() {
            return Numbers::default();
        }
        let item = self.gear_selected();
        let key = (
            self.inventory,
            self.career,
            self.gear_slot,
            item,
            self.gear_list,
            self.clock.ticks() / 30,
        );
        if let Some((k, n)) = self.gear_numbers.borrow().as_ref() {
            if *k == key {
                return *n;
            }
        }
        let trial = (self.gear_list && self.inventory.equipped(self.gear_slot) != item)
            .then(|| self.trying_on(self.gear_slot, item))
            .flatten();
        let worn = self.combat_sheet();
        let numbers = match trial {
            Some(t) => Numbers {
                own: t.player_sheet(),
                shown: t.combat_sheet(),
                worn,
            },
            None => Numbers {
                own: self.player_sheet(),
                shown: worn,
                worn: None,
            },
        };
        *self.gear_numbers.borrow_mut() = Some((key, numbers));
        numbers
    }
}
