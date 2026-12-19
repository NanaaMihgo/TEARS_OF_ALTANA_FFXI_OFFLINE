//! The pet gauge: the player's pet's name, HP, MP and TP, shown whenever a
//! pet is out (a Beastmaster's charmed or called pet, a Summoner's avatar
//! or spirit, a Dragoon's wyvern, a Puppetmaster's automaton, or a
//! Geomancer's luopan).
//!
//! What the original client does (read from its code, described here in
//! the engine's own words):
//! - the pet's line is drawn by the party list's own code, stacked just
//!   above the party list, for as long as the player's pet exists in the
//!   area (it goes with a release, the pet's despawn after it falls, and a
//!   zone change, and comes back when the pet is out again);
//! - the line is the pet's name, its HP as a bar at the same place a party
//!   row's HP bar stands, and its TP as a figure where a party row shows
//!   TP (grey under 1000, blue from 1000), under the same configuration
//!   flag the party rows' TP figures wait on (the engine's party rows
//!   always show TP, and so does its pet line), and never for a luopan;
//! - it has no MP bar: the pet's MP percentage the server sends is used
//!   only by the chat's pet substitutions;
//! - it is not one of the rows the party list's cursor walks (that extra
//!   row is the Adventuring Fellow's), so selecting it does not target
//!   the pet.
//!
//! The engine draws the Classic window that way (see
//! `crate::game::GameHud`); its frame, its place when there is no room
//! above the party list, the MP shown by the Modern window and the
//! Modern look are ENGINE-AUTHORED.

/// What the pet gauge shows. The viewer fills it from the host's pet
/// state; `None` on the HUD is no pet out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PetGauge {
    /// The pet's name.
    pub name: String,
    /// HP now and its maximum.
    pub hp: (u32, u32),
    /// MP now and its maximum (a zero maximum: the pet has no MP).
    pub mp: (u32, u32),
    /// TP (`None`: the pet has no TP, as a luopan).
    pub tp: Option<u32>,
}

impl PetGauge {
    /// The HP bar's fill (0..=1).
    pub fn hp_fraction(&self) -> f32 {
        fraction(self.hp)
    }
    /// The MP bar's fill (0..=1; 0 without MP).
    pub fn mp_fraction(&self) -> f32 {
        fraction(self.mp)
    }
    /// The sample the HUD layout editor places while no pet is out.
    pub fn sample() -> Self {
        Self {
            name: "Pet".into(),
            hp: (1, 1),
            mp: (0, 0),
            tp: Some(0),
        }
    }
}

fn fraction((value, max): (u32, u32)) -> f32 {
    if max == 0 {
        0.
    } else {
        (value.min(max) as f32 / max as f32).clamp(0., 1.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractions_follow_the_values_and_stay_in_range() {
        let g = PetGauge {
            name: "Wyvern".into(),
            hp: (45, 90),
            mp: (0, 0),
            tp: Some(1200),
        };
        assert_eq!(g.hp_fraction(), 0.5);
        assert_eq!(g.mp_fraction(), 0.);
        let over = PetGauge {
            hp: (120, 100),
            ..g.clone()
        };
        assert_eq!(over.hp_fraction(), 1.);
        let none = PetGauge { hp: (5, 0), ..g };
        assert_eq!(none.hp_fraction(), 0.);
    }
}
