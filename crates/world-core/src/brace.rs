//! Authored Guard defense, independent of retail jobs or shield formulas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Brace {
    pub active: u16,
    pub cooldown: u16,
}
impl Brace {
    pub fn begin(&mut self) -> bool {
        if self.cooldown != 0 || self.active != 0 {
            return false;
        }
        self.active = 45;
        self.cooldown = 180;
        true
    }
    pub fn cancel(&mut self) {
        self.active = 0;
    }
    pub fn tick(&mut self) {
        self.active = self.active.saturating_sub(1);
        self.cooldown = self.cooldown.saturating_sub(1);
    }
    pub fn validate(self) -> Result<(), String> {
        if self.active > 45
            || self.cooldown > 180
            || (self.active > 0 && self.cooldown.checked_sub(self.active) != Some(135))
        {
            return Err("Invalid saved brace timing.".into());
        }
        Ok(())
    }
    pub fn validate_context(
        self,
        role: crate::roles::Role,
        health: crate::health::Health,
        magic: crate::magic::Magic,
        practice: Option<crate::practice::Round>,
    ) -> Result<(), String> {
        self.validate()?;
        if self.active > 0
            && (role != crate::roles::Role::Guard
                || health.hp == 0
                || health.resting.is_some()
                || magic.casting.is_some()
                || practice.is_none_or(|r| !r.active() || r.player_swing.is_some()))
        {
            return Err("Saved brace has incompatible role, health or combat.".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; 4] {
        let mut b = [0; 4];
        b[..2].copy_from_slice(&self.active.to_le_bytes());
        b[2..].copy_from_slice(&self.cooldown.to_le_bytes());
        b
    }
    pub fn validate_career_context(
        self,
        role: crate::roles::Role,
        career: crate::jobs::Career,
        health: crate::health::Health,
        magic: crate::magic::Magic,
        practice: Option<crate::practice::Round>,
    ) -> Result<(), String> {
        self.validate_context(role, health, magic, practice)?;
        if self.active > 0 && !career.training_actions_allowed() {
            return Err("Career cannot use a training brace.".into());
        }
        Ok(())
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != 4 {
            return Err("Invalid brace record size.".into());
        }
        let v = Self {
            active: u16::from_le_bytes(b[..2].try_into().unwrap()),
            cooldown: u16::from_le_bytes(b[2..].try_into().unwrap()),
        };
        v.validate()?;
        Ok(v)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timing_and_cancel_preserve_cooldown() {
        let mut b = Brace::default();
        assert!(b.begin());
        for _ in 0..45 {
            assert_eq!(Brace::decode(&b.encode()).unwrap(), b);
            b.tick();
        }
        assert_eq!(b.active, 0);
        assert_eq!(b.cooldown, 135);
        assert!(!b.begin());
        for _ in 0..135 {
            b.tick();
        }
        assert!(b.begin());
        b.cancel();
        assert_eq!(b.cooldown, 180);
        assert!(!b.begin());
        assert!(Brace {
            active: 45,
            cooldown: 1
        }
        .validate()
        .is_err());
    }
}
