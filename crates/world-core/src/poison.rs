//! Authored target-local Wasp Sting poison. Relative host ticks freeze on pause.
use crate::{
    dagger_study::Study,
    practice::{Opponent, Round},
};
pub const RECORD_SIZE: usize = 32;
pub const PERIOD: u16 = 120;
pub const DAMAGE: u16 = 2;
pub const MAX_DURATION: u16 = 1080;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effect {
    pub target: Opponent,
    pub remaining: u16,
    pub elapsed: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Poison(Option<Effect>);
impl Poison {
    pub fn effect(self) -> Option<Effect> {
        self.0
    }
    pub(crate) fn apply(&mut self, target: Opponent, tp: u16) {
        debug_assert!((1000..=3000).contains(&tp));
        self.0 = Some(Effect {
            target,
            remaining: (u32::from(tp) * 360 / 1000) as u16,
            elapsed: 0,
        });
    }
    /// Encounter termination cancels the effect; leaving melee reach does not.
    pub(crate) fn reconcile(&mut self, round: Option<Round>) {
        if self
            .0
            .is_some_and(|e| round.is_none_or(|r| !r.active() || r.opponent != e.target))
        {
            self.0 = None;
        }
    }
    pub(crate) fn tick(&mut self) -> Option<(Opponent, u16)> {
        let effect = self.0.as_mut()?;
        effect.remaining -= 1;
        effect.elapsed += 1;
        let impact = if effect.elapsed == PERIOD {
            effect.elapsed = 0;
            Some((effect.target, DAMAGE))
        } else {
            None
        };
        if effect.remaining == 0 {
            self.0 = None;
        }
        impact
    }
    pub fn validate_context(self, study: Study, round: Option<Round>) -> Result<(), String> {
        if let Some(effect) = self.0 {
            if !study.learned()
                || !(1..=MAX_DURATION).contains(&effect.remaining)
                || effect.elapsed >= PERIOD
                || round.is_none_or(|r| !r.active() || r.opponent != effect.target)
            {
                return Err("Invalid active poison context.".into());
            }
        }
        if round.is_some_and(|r| r.requires_dagger_rules()) && !study.enabled() {
            return Err("Poison notice requires dagger rules.".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut bytes = [0; RECORD_SIZE];
        if let Some(effect) = self.0 {
            bytes[..4].copy_from_slice(b"PSN1");
            bytes[4..6].copy_from_slice(&effect.target.tag().to_le_bytes());
            bytes[6..8].copy_from_slice(&effect.remaining.to_le_bytes());
            bytes[8..10].copy_from_slice(&effect.elapsed.to_le_bytes());
            bytes[10..14].copy_from_slice(&effect.target.area_id().to_le_bytes());
            bytes[16..24].copy_from_slice(&identity().to_le_bytes());
        }
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        Self::decode_with_area(bytes, false)
    }
    pub fn decode_with_area(bytes: &[u8], area: bool) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid poison extent.".into());
        }
        if bytes == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        let target = Opponent::decode_target(
            u16::from_le_bytes(bytes[4..6].try_into().unwrap()),
            u32::from_le_bytes(bytes[10..14].try_into().unwrap()),
            area,
        )?;
        let remaining = u16::from_le_bytes(bytes[6..8].try_into().unwrap());
        let elapsed = u16::from_le_bytes(bytes[8..10].try_into().unwrap());
        if &bytes[..4] != b"PSN1"
            || bytes[14..16] != [0; 2]
            || bytes[24..] != [0; 8]
            || u64::from_le_bytes(bytes[16..24].try_into().unwrap()) != identity()
            || !(1..=MAX_DURATION).contains(&remaining)
            || elapsed >= PERIOD
        {
            return Err("Unknown or invalid poison rules.".into());
        }
        Ok(Self(Some(Effect {
            target,
            remaining,
            elapsed,
        })))
    }
}
pub fn identity() -> u64 {
    b"own-wasp-poison-v1:duration360*tp/1000:tp1000..3000:damage2:period120:refresh-no-stack:relative-host-ticks:active-target-only:no-tp-study".iter().fold(0xcbf29ce484222325, |h,b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tp_changes_duration_refresh_does_not_stack_and_last_tick_resolves() {
        for (tp, ticks, impacts) in [(1000, 360, 3), (2000, 720, 6), (3000, 1080, 9)] {
            let mut poison = Poison::default();
            poison.apply(Opponent::Scout, tp);
            assert_eq!(poison.effect().unwrap().remaining, ticks);
            let mut count = 0;
            for _ in 0..ticks {
                if poison.tick().is_some() {
                    count += 1;
                }
            }
            assert_eq!(count, impacts);
            assert!(poison.effect().is_none());
            assert_eq!(poison.tick(), None);
        }
        let mut poison = Poison::default();
        poison.apply(Opponent::Scout, 3000);
        for _ in 0..119 {
            poison.tick();
        }
        poison.apply(Opponent::Scout, 1000);
        assert_eq!(
            poison.effect().unwrap(),
            Effect {
                target: Opponent::Scout,
                remaining: 360,
                elapsed: 0
            }
        );
        for _ in 0..37 {
            poison.tick();
        }
        assert_eq!(Poison::decode(&poison.encode()).unwrap(), poison);
        for at in [0, 4, 7, 9, 10, 16, 24, 31] {
            let mut bytes = poison.encode();
            bytes[at] ^= 255;
            assert!(Poison::decode(&bytes).is_err());
        }
        let mut other = Round::default();
        other.opponent = Opponent::Rival;
        poison.reconcile(Some(other));
        assert!(poison.effect().is_none());
    }
}
