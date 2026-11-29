//! Utsusemi shadow primitive (`docs/NINJA_CENSUS.md` consumer 1). This is a pure,
//! persisted per-recipient store. No authority path consumes it yet, and
//! Ninja stays gated.
//!
//! Authored offline policy (community-documented, not certified retail):
//! - Ichi (native 338) grants 3 shadows; Ni (native 339) grants 3 shadows.
//!   Both last 900 seconds.
//! - Ichi takes no effect while any shadow remains. Ni replaces any existing
//!   image.
//! - Each absorbed single-target physical hit removes one shadow. At zero the
//!   image ends.

pub const RECORD_SIZE: usize = 16;
const MAGIC: &[u8; 8] = b"FFXIUTS1";
pub const DURATION: u32 = 900 * 60;
pub const ICHI: u16 = 338;
pub const NI: u16 = 339;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Ichi,
    Ni,
}
impl Tier {
    pub fn native(self) -> u16 {
        match self {
            Self::Ichi => ICHI,
            Self::Ni => NI,
        }
    }
    fn shadows(self) -> u8 {
        3
    }
    fn code(self) -> u8 {
        match self {
            Self::Ichi => 1,
            Self::Ni => 2,
        }
    }
    fn decode(b: u8) -> Option<Self> {
        match b {
            1 => Some(Self::Ichi),
            2 => Some(Self::Ni),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Image {
    tier: Option<Tier>,
    shadows: u8,
    remaining: u32,
}
impl Image {
    /// An active image needs the save147 tail.
    pub fn used(self) -> bool {
        self.tier.is_some()
    }
    pub fn shadows(self) -> u8 {
        self.shadows
    }
    pub fn tier(self) -> Option<Tier> {
        self.tier
    }
    pub fn remaining(self) -> u32 {
        self.remaining
    }
    /// Whether a released cast of `tier` would take effect now.
    pub fn admits(self, tier: Tier) -> bool {
        tier == Tier::Ni || self.shadows == 0
    }
    /// Apply a released cast. `false` means no effect, with the payment kept.
    pub fn cast(&mut self, tier: Tier) -> bool {
        if !self.admits(tier) {
            return false;
        }
        *self = Self {
            tier: Some(tier),
            shadows: tier.shadows(),
            remaining: DURATION,
        };
        true
    }
    /// One single-target physical hit. `true` means a shadow absorbed it.
    pub fn absorb(&mut self) -> bool {
        if self.shadows == 0 {
            return false;
        }
        self.shadows -= 1;
        if self.shadows == 0 {
            *self = Self::default();
        }
        true
    }
    /// Dispel or KO ends the image.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn tick(&mut self) {
        if self.shadows > 0 {
            self.remaining = self.remaining.saturating_sub(1);
            if self.remaining == 0 {
                *self = Self::default();
            }
        }
    }
    pub fn validate(self) -> Result<(), String> {
        let ok = match self.tier {
            None => self.shadows == 0 && self.remaining == 0,
            Some(t) => {
                self.shadows > 0
                    && self.shadows <= t.shadows()
                    && self.remaining > 0
                    && self.remaining <= DURATION
            }
        };
        if ok {
            Ok(())
        } else {
            Err("Invalid Utsusemi image".into())
        }
    }
    /// All zero while unused, so predecessor bytes never change.
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if let Some(t) = self.tier {
            b[..8].copy_from_slice(MAGIC);
            b[8] = t.code();
            b[9] = self.shadows;
            b[12..16].copy_from_slice(&self.remaining.to_le_bytes());
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid Utsusemi record extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..8] != MAGIC {
            return Err("Invalid Utsusemi record header".into());
        }
        let out = Self {
            tier: Some(Tier::decode(b[8]).ok_or("Unknown Utsusemi tier")?),
            shadows: b[9],
            remaining: u32::from_le_bytes(b[12..16].try_into().unwrap()),
        };
        if out.encode()? != b {
            return Err("Noncanonical Utsusemi record".into());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn utsusemi_ichi_waits_for_zero_ni_overwrites_and_hits_consume() {
        let mut image = Image::default();
        assert_eq!(Image::decode(&image.encode().unwrap()).unwrap(), image);
        assert!(!image.absorb(), "no image absorbs nothing");
        assert!(image.cast(Tier::Ichi));
        assert_eq!((image.shadows(), image.remaining()), (3, DURATION));
        assert!(image.absorb());
        assert!(
            !image.cast(Tier::Ichi),
            "Ichi takes no effect over a shadow"
        );
        assert_eq!(image.shadows(), 2);
        assert!(image.cast(Tier::Ni), "Ni replaces the image");
        assert_eq!((image.tier(), image.shadows()), (Some(Tier::Ni), 3));
        let bytes = image.encode().unwrap();
        assert_eq!(Image::decode(&bytes).unwrap(), image);
        for _ in 0..3 {
            assert!(image.absorb());
        }
        assert_eq!(image, Image::default());
        assert!(!image.absorb());
        assert!(image.cast(Tier::Ichi), "Ichi works again at zero");
    }
    #[test]
    fn utsusemi_expiry_clear_and_noncanonical_records_refuse() {
        let mut image = Image::default();
        image.cast(Tier::Ichi);
        for _ in 0..DURATION - 1 {
            image.tick();
        }
        assert_eq!(image.remaining(), 1);
        image.tick();
        assert_eq!(image, Image::default());
        image.cast(Tier::Ni);
        let good = image.encode().unwrap();
        for (at, value) in [(8, 3), (9, 0), (9, 4), (12, 0), (10, 1)] {
            let mut bad = good;
            bad[at] = value;
            if at == 12 {
                bad[12..16].fill(0);
            }
            assert!(Image::decode(&bad).is_err(), "byte {at}");
        }
        image.clear();
        assert_eq!(image.encode().unwrap(), [0; RECORD_SIZE]);
    }
}
