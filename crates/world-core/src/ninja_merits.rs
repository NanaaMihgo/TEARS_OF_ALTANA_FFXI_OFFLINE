//! Ninja job merits (gated). Categories follow BG-Wiki's Merit Points page
//! (community data, current client); the era cut and every magnitude below
//! are authored offline policy:
//! - Group 1 (row cap 5, group total 10): Subtle Blow (+1 per rank) and the
//!   six elemental ninjutsu effects (+2% potency per rank on that element).
//! - Group 2 (row cap 5, group total 5): Ninjutsu Magic Accuracy (+5 to the
//!   shared resist threshold per rank).
//!
//! Ranks require main Ninja level 75 and spend the shared merit pool.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Merit {
    SubtleBlow,
    Katon,
    Hyoton,
    Huton,
    Doton,
    Raiton,
    Suiton,
    NinjutsuAccuracy,
}
impl Merit {
    pub const ALL: [Self; 8] = [
        Self::SubtleBlow,
        Self::Katon,
        Self::Hyoton,
        Self::Huton,
        Self::Doton,
        Self::Raiton,
        Self::Suiton,
        Self::NinjutsuAccuracy,
    ];
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|m| *m == self).unwrap()
    }
    pub fn decode(b: u8) -> Option<Self> {
        Self::ALL.get(usize::from(b)).copied()
    }
    pub fn group(self) -> u8 {
        if self == Self::NinjutsuAccuracy {
            2
        } else {
            1
        }
    }
    /// The resource element (0 fire … 5 water) of an elemental row.
    pub fn element(self) -> Option<u8> {
        Some(match self {
            Self::Katon => 0,
            Self::Hyoton => 1,
            Self::Huton => 2,
            Self::Doton => 3,
            Self::Raiton => 4,
            Self::Suiton => 5,
            _ => return None,
        })
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::SubtleBlow => "Subtle Blow Effect",
            Self::Katon => "Katon Effect",
            Self::Hyoton => "Hyoton Effect",
            Self::Huton => "Huton Effect",
            Self::Doton => "Doton Effect",
            Self::Raiton => "Raiton Effect",
            Self::Suiton => "Suiton Effect",
            Self::NinjutsuAccuracy => "Ninjutsu Magic Accuracy",
        }
    }
}
pub const ROW_CAP: u8 = 5;
pub fn group_cap(group: u8) -> u8 {
    if group == 1 {
        10
    } else {
        5
    }
}
pub const EARNED_LEVEL: u8 = 75;

/// Allocated ranks, one byte per row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ranks(pub [u8; 8]);
impl Ranks {
    pub fn rank(self, m: Merit) -> u8 {
        self.0[m.index()]
    }
    pub fn spent(self) -> u8 {
        self.0.iter().sum()
    }
    pub fn spent_group(self, group: u8) -> u8 {
        Merit::ALL
            .into_iter()
            .filter(|m| m.group() == group)
            .map(|m| self.rank(m))
            .sum()
    }
    /// Whether one more rank of `m` fits the row and group caps.
    pub fn admits(self, m: Merit) -> bool {
        self.rank(m) < ROW_CAP && self.spent_group(m.group()) < group_cap(m.group())
    }
    pub fn validate(self) -> Result<(), String> {
        if self.0.iter().any(|r| *r > ROW_CAP)
            || self.spent_group(1) > group_cap(1)
            || self.spent_group(2) > group_cap(2)
        {
            return Err("Invalid Ninja merit ranks".into());
        }
        Ok(())
    }
    /// Subtle Blow merit bonus.
    pub fn subtle_blow(self) -> u16 {
        u16::from(self.rank(Merit::SubtleBlow))
    }
    /// Elemental ninjutsu potency percent bonus for a resource element.
    pub fn element_percent(self, element: u8) -> u16 {
        Merit::ALL
            .into_iter()
            .find(|m| m.element() == Some(element))
            .map_or(0, |m| 2 * u16::from(self.rank(m)))
    }
    /// Ninjutsu resist-threshold bonus.
    pub fn accuracy(self) -> i16 {
        5 * i16::from(self.rank(Merit::NinjutsuAccuracy))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ninja_merit_caps_and_effects() {
        let mut r = Ranks::default();
        assert!(r.admits(Merit::Katon));
        r.0[Merit::Katon.index()] = 5;
        assert!(!r.admits(Merit::Katon), "row cap");
        r.0[Merit::Hyoton.index()] = 5;
        assert!(!r.admits(Merit::SubtleBlow), "group 1 total");
        assert!(r.admits(Merit::NinjutsuAccuracy));
        assert_eq!(r.element_percent(0), 10);
        assert_eq!(r.element_percent(6), 0);
        r.0[Merit::SubtleBlow.index()] = 1;
        assert!(r.validate().is_err());
        assert_eq!(Merit::decode(7), Some(Merit::NinjutsuAccuracy));
        assert_eq!(Merit::decode(8), None);
    }
}
