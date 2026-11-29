//! Authored durable character health and fixed-tick rest, not retail formulas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RestMode {
    #[default]
    HpOnly,
    HpMp,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Health {
    pub hp: u16,
    pub resting: Option<u16>,
    pub rest_mode: RestMode,
}
impl Default for Health {
    fn default() -> Self {
        Self {
            hp: 100,
            resting: None,
            rest_mode: RestMode::HpOnly,
        }
    }
}
impl Health {
    pub fn validate(self) -> Result<(), String> {
        self.validate_for_cap(100)
    }
    pub fn validate_for_cap(self, cap: u16) -> Result<(), String> {
        if cap == 0
            || cap > crate::resources::MAX_RESOURCE
            || self.hp > cap
            || self.resting.is_some_and(|n| {
                n >= 120 || self.hp == 0 || (self.hp == cap && self.rest_mode == RestMode::HpOnly)
            })
        {
            return Err("Invalid saved health/rest phase.".into());
        }
        Ok(())
    }
    pub fn heal(&mut self, amount: u16) -> bool {
        self.heal_for_cap(amount, 100)
    }
    pub fn heal_for_cap(&mut self, amount: u16, cap: u16) -> bool {
        if self.hp == 0 || self.hp >= cap {
            return false;
        }
        self.hp = self.hp.saturating_add(amount).min(cap);
        if self.hp == cap && self.rest_mode == RestMode::HpOnly {
            self.resting = None;
        }
        true
    }
    /// True only on a recovery pulse. Old imported HP-only rests retain timing.
    pub fn tick(&mut self) -> bool {
        self.tick_for_cap(100)
    }
    pub fn tick_for_cap(&mut self, cap: u16) -> bool {
        if let Some(n) = &mut self.resting {
            *n += 1;
            if *n == 120 {
                self.resting = Some(0);
                self.heal_for_cap(5, cap);
                return true;
            }
        }
        false
    }
    pub fn encode(self) -> [u8; 8] {
        let mut b = [0; 8];
        b[..2].copy_from_slice(&self.hp.to_le_bytes());
        b[2..4].copy_from_slice(&self.resting.unwrap_or(u16::MAX).to_le_bytes());
        b[4..6].copy_from_slice(&(u16::from(self.rest_mode == RestMode::HpMp)).to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        Self::decode_for_cap(b, 100)
    }
    pub fn decode_for_cap(b: &[u8], cap: u16) -> Result<Self, String> {
        if b.len() != 8 || b[6..] != [0; 2] {
            return Err("Invalid health record.".into());
        }
        let phase = u16::from_le_bytes(b[2..4].try_into().unwrap());
        let h = Self {
            hp: u16::from_le_bytes(b[..2].try_into().unwrap()),
            resting: (phase != u16::MAX).then_some(phase),
            rest_mode: match u16::from_le_bytes(b[4..6].try_into().unwrap()) {
                0 => RestMode::HpOnly,
                1 => RestMode::HpMp,
                _ => return Err("Unknown recovery mode.".into()),
            },
        };
        h.validate_for_cap(cap)?;
        Ok(h)
    }
    pub fn label(self) -> String {
        self.label_for_cap(100)
    }
    pub fn label_for_cap(self, cap: u16) -> String {
        if self.hp == 0 {
            format!("HP 0/{cap} | Downed: R Return to spawn")
        } else if let Some(n) = self.resting {
            format!(
                "HP {}/{cap} | Resting {} {:.2}/2s | H/WASD Stop",
                self.hp,
                if self.rest_mode == RestMode::HpMp {
                    "HP/MP"
                } else {
                    "HP"
                },
                f32::from(n) / 60.
            )
        } else {
            format!("HP {}/{cap} | H Rest | 1 Salve | 2 Medic Restore", self.hp)
        }
    }
    pub fn validate_context(
        self,
        round: Option<crate::practice::Round>,
        magic: crate::magic::Magic,
    ) -> Result<(), String> {
        self.validate_context_for_caps(round, magic, crate::resources::Caps::LEGACY)
    }
    pub fn validate_context_for_caps(
        self,
        round: Option<crate::practice::Round>,
        magic: crate::magic::Magic,
        caps: crate::resources::Caps,
    ) -> Result<(), String> {
        self.validate_context_with_recovery(round, magic, caps, false)
    }
    /// The authority proves another real recipient needs the same rest pulse.
    /// This never changes the saved phase or grants a recovery pulse on decode.
    pub fn validate_context_with_recovery(
        self,
        round: Option<crate::practice::Round>,
        magic: crate::magic::Magic,
        caps: crate::resources::Caps,
        other_recovery: bool,
    ) -> Result<(), String> {
        self.validate_for_cap(caps.hp)?;
        if self.resting.is_some() && self.hp == caps.hp && magic.mana == caps.mp && !other_recovery
        {
            return Err("Saved rest has no missing HP or MP.".into());
        }
        if round.is_some_and(|r| r.player_hp != self.hp)
            || (self.resting.is_some()
                && (magic.casting.is_some() || round.is_some_and(|r| r.active())))
        {
            return Err("Saved health disagrees with combat/rest state.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rest_cannot_revive_or_overflow_and_records_are_bounded() {
        for hp in [0, 100, 101] {
            assert!(Health {
                hp,
                resting: Some(0),
                rest_mode: RestMode::HpOnly
            }
            .validate()
            .is_err());
        }
        let mut downed = Health {
            hp: 0,
            resting: None,
            rest_mode: crate::health::RestMode::HpOnly,
        };
        assert!(!downed.heal(30));
        assert_eq!(Health::decode(&downed.encode()).unwrap(), downed);
        let mut h = Health {
            hp: 98,
            resting: Some(119),
            rest_mode: crate::health::RestMode::HpOnly,
        };
        h.tick();
        assert_eq!(h, Health::default());
        let mut bad = h.encode();
        bad[4] = 2;
        assert!(Health::decode(&bad).is_err());
        assert!(Health::decode(&bad[..7]).is_err());
        assert!(Health {
            hp: 50,
            resting: Some(120),
            rest_mode: crate::health::RestMode::HpOnly,
        }
        .validate()
        .is_err());
    }
}
