//! Authored training roles, independent of retail job IDs and formulas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Role {
    #[default]
    Medic = 1,
    Guard = 2,
}
impl Role {
    pub fn decode(id: u32) -> Result<Self, String> {
        match id {
            1 => Ok(Self::Medic),
            2 => Ok(Self::Guard),
            _ => Err("Unknown saved training role.".into()),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Medic => "Medic",
            Self::Guard => "Guard",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Medic => Self::Guard,
            Self::Guard => Self::Medic,
        }
    }
    pub fn damage_bonus(self) -> u16 {
        match self {
            Self::Medic => 0,
            Self::Guard => 5,
        }
    }
    pub fn can_restore(self) -> bool {
        self == Self::Medic
    }
}
