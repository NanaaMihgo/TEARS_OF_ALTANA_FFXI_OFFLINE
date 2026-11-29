//! Initial Monk hand-to-hand progression. Owned Combo is a threefold attack;
//! proficiency gain/threshold, damage scaling and recovery are authored rules.
use crate::{
    inventory::Item,
    jobs::{Career, Job},
    tactical::Tactical,
};
pub const RECORD_SIZE: usize = 16;
pub const COMBO_ID: u16 = 1;
pub const THRESHOLD: u16 = 5;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Study {
    enabled: bool,
    proficiency: u16,
}
impl Study {
    /// Compatibility projection for the explicitly adopted numeric skill policy.
    pub fn from_skill_projection(points: u16) -> Self {
        Self {
            enabled: true,
            proficiency: points.min(THRESHOLD),
        }
    }

    pub fn start(tp: Tactical, career: Career) -> Result<Self, String> {
        let mut state = Self::default();
        if !state.adopt(tp, career) {
            return Err("Hand study requires Monk, TP and hand-to-hand rules.".into());
        }
        Ok(state)
    }
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn proficiency(self) -> u16 {
        self.proficiency
    }
    pub fn learned(self) -> bool {
        self.enabled && self.proficiency == THRESHOLD
    }
    pub fn supported(career: Career, weapon: Option<Item>) -> bool {
        career.hand_to_hand_enabled()
            && career.main() == Some(Job::Monk)
            && matches!(weapon, None | Some(Item::Cesti))
    }
    pub(crate) fn adopt(&mut self, tp: Tactical, career: Career) -> bool {
        if self.enabled
            || !tp.enabled()
            || !career.hand_to_hand_enabled()
            || career.main() != Some(Job::Monk)
        {
            return false;
        }
        self.enabled = true;
        true
    }
    pub(crate) fn hit(&mut self, career: Career, weapon: Option<Item>, damage: u16) -> bool {
        let learned = self.learned();
        if self.enabled && damage > 0 && Self::supported(career, weapon) {
            self.proficiency = self.proficiency.saturating_add(1).min(THRESHOLD);
        }
        !learned && self.learned()
    }
    pub fn validate_context(self, tp: Tactical, career: Career) -> Result<(), String> {
        if self.proficiency > THRESHOLD
            || (!self.enabled && self.proficiency != 0)
            || (self.enabled
                && (!tp.enabled()
                    || !(career.hand_to_hand_enabled()
                        || tp.skills.enabled() && crate::campaign_timing::enabled(career))))
        {
            return Err("Invalid hand-to-hand study context.".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        if !self.enabled {
            return [0; RECORD_SIZE];
        }
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(b"HTP1");
        b[4..6].copy_from_slice(&self.proficiency.to_le_bytes());
        b[8..].copy_from_slice(&identity().to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid hand study extent.".into());
        }
        if b == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        let proficiency = u16::from_le_bytes(b[4..6].try_into().unwrap());
        if &b[..4] != b"HTP1"
            || b[6..8] != [0; 2]
            || proficiency > THRESHOLD
            || u64::from_le_bytes(b[8..].try_into().unwrap()) != identity()
        {
            return Err("Unknown hand study rules.".into());
        }
        Ok(Self {
            enabled: true,
            proficiency,
        })
    }
}
pub(crate) fn impact_damage(strike: u16, tp: u16) -> u16 {
    ((u32::from(strike) * u32::from(tp)) / 1000).min(u32::from(u16::MAX)) as u16
}
pub fn identity() -> u64 {
    b"own-hand-study-v1:monk:unarmed-cesti:positive-melee+1:cap5:unlock-combo1:tp1000-min-all-spent:three-immediate-impacts-strike*tp/1000:terminal-cancels-rest:recovery60".iter().fold(0xcbf29ce484222325, |h,b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn monk() -> Career {
        let mut c = Career::start_timed(Job::Monk).unwrap();
        let mut bag = crate::inventory::Bag::default();
        assert!(crate::hand_to_hand::adopt(
            &mut c,
            &mut bag,
            crate::jobs::ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            },
            Default::default()
        )
        .unwrap());
        c
    }
    #[test]
    fn hand_study_only_positive_supported_hands_learn_once_and_record_is_strict() {
        let c = monk();
        let tp = Tactical::start(c).unwrap();
        let mut s = Study::start(tp, c).unwrap();
        assert!(!s.adopt(tp, c));
        for _ in 0..8 {
            assert!(!s.hit(c, Some(Item::OnionStaff), 29));
            assert!(!s.hit(c, Some(Item::Cesti), 0));
            assert!(!s.hit(Career::start_timed(Job::Warrior).unwrap(), None, 20));
        }
        for _ in 0..4 {
            assert!(!s.hit(c, None, 28));
        }
        assert!(s.hit(c, Some(Item::Cesti), 29));
        assert!(!s.hit(c, None, 28));
        assert_eq!(s.proficiency(), 5);
        assert_eq!(Study::decode(&s.encode()).unwrap(), s);
        for at in [0, 4, 6, 8] {
            let mut b = s.encode();
            b[at] = 255;
            assert!(Study::decode(&b).is_err());
        }
        assert!(s.validate_context(Tactical::default(), c).is_err());
        assert!(s
            .validate_context(tp, Career::start_timed(Job::Monk).unwrap())
            .is_err());
        assert!(Study::start(tp, Career::start_timed(Job::Monk).unwrap()).is_err());
        assert_eq!(impact_damage(29, 1000), 29);
        assert_eq!(impact_damage(29, 3000), 87);
    }
}
