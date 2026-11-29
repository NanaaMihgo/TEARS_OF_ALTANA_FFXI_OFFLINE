//! Actor-scoped combat Curse, independent of the limit-break quest curse.
//! Its potency and proc rules are explicit offline challenge policy, not a
//! claim about retail enemy behavior.

pub const SOURCE: &str = include_str!("../content/campaign/combat-curse.txt");
pub const ACTORS: usize = 7;
pub const DURATION_TICKS: u16 = 900;
pub const PROC_CHANCE_PERCENT: u8 = 20;
pub const HEALING_REDUCTION_PERCENT: u16 = 50;

pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).eq([
        "FFXI_COMBAT_CURSE 1",
        "policy authored-offline challenge-only castle-zvahl-keep-demon-knight-successful-hit",
        "policy proc-percent 20 duration-ticks 900 healing-received-percent 50",
        "actors player companion-roster-1-through-6 tick-at-60hz pause-freeze travel-retain death-clear",
    ]) {
        return Err("Unknown authored combat Curse policy; preserve save".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context {
    remaining: [u16; ACTORS],
}

impl Context {
    pub fn remaining(self, actor: u8) -> u16 {
        self.remaining.get(usize::from(actor)).copied().unwrap_or(0)
    }

    pub fn apply(&mut self, actor: u8) -> u16 {
        if let Some(ticks) = self.remaining.get_mut(usize::from(actor)) {
            *ticks = DURATION_TICKS;
            *ticks
        } else {
            0
        }
    }

    pub fn clear(&mut self, actor: u8) {
        if let Some(ticks) = self.remaining.get_mut(usize::from(actor)) {
            *ticks = 0;
        }
    }

    pub fn restore_actor(&mut self, actor: u8, ticks: u16) -> Result<(), String> {
        if ticks > DURATION_TICKS {
            return Err("Combat Curse duration exceeds authored bound".into());
        }
        let slot = self
            .remaining
            .get_mut(usize::from(actor))
            .ok_or("Combat Curse actor out of range")?;
        *slot = ticks;
        Ok(())
    }

    pub fn tick(&mut self) -> [u16; ACTORS] {
        for ticks in &mut self.remaining {
            *ticks = ticks.saturating_sub(1);
        }
        self.remaining
    }

    pub fn validate(self) -> Result<(), String> {
        validate_definition()?;
        if self.remaining.iter().any(|ticks| *ticks > DURATION_TICKS) {
            return Err("Combat Curse duration exceeds authored bound".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_is_strict_and_actor_lifecycle_is_bounded() {
        validate_definition().unwrap();
        let mut curse = Context::default();
        assert_eq!(curse.apply(0), DURATION_TICKS);
        assert_eq!(curse.apply(6), DURATION_TICKS);
        assert_eq!(curse.apply(7), 0);
        assert_eq!(curse.tick()[0], DURATION_TICKS - 1);
        curse.clear(0);
        assert_eq!(curse.remaining(0), 0);
        for _ in 0..DURATION_TICKS {
            curse.tick();
        }
        assert_eq!(curse.remaining(6), 0);
        assert!(curse.validate().is_ok());
    }
}
