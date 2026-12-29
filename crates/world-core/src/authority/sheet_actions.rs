//! The numbers of the equipment screen: the player's own as the host's rules
//! have them now, and as they would be with another piece on.
use super::*;
use crate::{inventory::Item, loadout::Slot};

/// What the equipment screen shows beside the attributes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CombatSheet {
    pub attack: u16,
    pub defense: u16,
    pub accuracy: u16,
    pub evasion: u16,
    /// Ranged attack and accuracy; `None` without a ranged weapon.
    pub ranged: Option<(u16, u16)>,
    /// Fire, Ice, Wind, Earth, Thunder, Water, Light, Dark: the points of
    /// magic evasion against the element that gear, food, the gear's part of
    /// a bar spell and the held runes give.
    pub resistance: [i32; 8],
}

impl State {
    /// `None` before the full combat rules (`crate::physical`) are adopted.
    pub fn combat_sheet(&self) -> Option<CombatSheet> {
        if !self.party_battle.physical.enabled() {
            return None;
        }
        let f = crate::physical::player(self);
        let ranged = crate::ranged_gear::shot(
            self.inventory.equipped(Slot::Range),
            self.inventory.equipped(Slot::Ammo),
            self.career,
        )
        .ok()
        .map(|shot| {
            let r = crate::ranged_combat::player(self, shot);
            (r.attack, r.accuracy)
        });
        Some(CombatSheet {
            attack: f.attack,
            defense: f.defense,
            accuracy: f.accuracy,
            evasion: f.evasion,
            ranged,
            resistance: std::array::from_fn(|e| self.element_resistance(e as u8)),
        })
    }
    fn element_resistance(&self, element: u8) -> i32 {
        let runes: i32 = self
            .expansion
            .runes(self.clock.ticks())
            .iter()
            .filter(|r| r.rune.resists() as u8 == element)
            .map(|r| i32::from(r.power))
            .sum();
        self.gear_element_evasion(element) + runes
    }
    /// This character with `item` in `slot`, taken from the inventory or a Mog
    /// Wardrobe (or with the slot empty). `None` where it cannot be worn.
    pub fn trying_on(&self, slot: Slot, item: Option<Item>) -> Option<State> {
        let mut trial = self.clone();
        let bag = &mut trial.inventory;
        if bag.equipped(slot) == item {
            return Some(trial);
        }
        if let Some(item) = item {
            if !crate::gear_mods::race_allows(item, self.party_battle.race_attributes.race()) {
                return None;
            }
            if bag.count(item) <= bag.equipped_count(item) {
                trial.mog_room.bags.fetch(bag, slot, item).ok()?;
            }
        }
        bag.equip_slot(slot, item, self.career).then_some(trial)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear_mods::Mod;
    use crate::jobs::Job;

    /// The sheet is the fighter the rules use, and a tried piece moves it
    /// without touching the character.
    #[test]
    fn a_tried_piece_moves_the_real_numbers_only_in_the_trial() {
        let belt = crate::kept_gear::rows()
            .iter()
            .find(|r| {
                Mod::element_evasion(0).is_some_and(|m| r.modifier(m) > 0)
                    && r.jobs & (1 << Job::Warrior as u8) != 0
                    && Slot::ALL
                        .into_iter()
                        .skip(4)
                        .any(|s| crate::loadout::supports_slot(s, r.item))
            })
            .expect("a piece with fire resistance");
        let slot = Slot::ALL
            .into_iter()
            .skip(4)
            .find(|s| crate::loadout::supports_slot(*s, belt.item))
            .unwrap();
        let mut h = super::super::gear_tests::with(Job::Warrior, &[]);
        let career = h.state.career;
        assert!(h.state.as_mut().inventory.add(belt.item, 1));
        let before = h.state.inventory;
        let now = h.state.combat_sheet().expect("the full rules");
        let f = crate::physical::player(&h.state);
        assert_eq!(
            (now.attack, now.defense, now.accuracy, now.evasion),
            (f.attack, f.defense, f.accuracy, f.evasion)
        );
        let trial = h
            .state
            .trying_on(slot, Some(belt.item))
            .expect("worn at 99");
        let then = trial.combat_sheet().unwrap();
        assert_eq!(
            then.resistance[0] - now.resistance[0],
            belt.modifier(Mod::element_evasion(0).unwrap())
        );
        assert_eq!(h.state.inventory, before);
        // Worn, the numbers are those of the trial.
        assert!(h
            .state
            .as_mut()
            .inventory
            .equip_slot(slot, Some(belt.item), career));
        assert_eq!(h.state.combat_sheet().unwrap(), then);
        // Nothing to try: it is not owned.
        assert!(h
            .state
            .trying_on(Slot::Body, Some(Item::BronzeHarness))
            .is_none_or(|t| t.inventory.count(Item::BronzeHarness) > 0));
    }
}
