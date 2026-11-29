//! Initial dagger progression: owned Wasp Sting description, authored learning.
use crate::{
    inventory::Item,
    jobs::{Career, Job},
    tactical::Tactical,
};
pub const RECORD_SIZE: usize = 16;
pub const WASP_STING_ID: u16 = 16;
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
        let mut study = Self::default();
        if !study.adopt(tp, career) {
            return Err("Starting dagger study requires TP and starter equipment rules.".into());
        }
        Ok(study)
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
    pub fn starting_job(job: Job) -> bool {
        job == Job::Thief
    }
    /// Initial supported subset; broader retail job eligibility remains open.
    pub fn supported(career: Career, weapon: Option<Item>) -> bool {
        career.main() == Some(Job::Thief)
            && matches!(weapon, Some(Item::OnionDagger | Item::BronzeKnife))
    }
    pub(crate) fn adopt(&mut self, tp: Tactical, career: Career) -> bool {
        if self.enabled || !tp.enabled() || !career.equipment_enabled() {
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
            || (self.enabled && (!tp.enabled() || !career.equipment_enabled()))
        {
            return Err("Invalid dagger study context.".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        if !self.enabled {
            return [0; RECORD_SIZE];
        }
        let mut bytes = [0; RECORD_SIZE];
        bytes[..4].copy_from_slice(b"DGP1");
        bytes[4..6].copy_from_slice(&self.proficiency.to_le_bytes());
        bytes[8..].copy_from_slice(&identity().to_le_bytes());
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid dagger study extent.".into());
        }
        if bytes == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        let proficiency = u16::from_le_bytes(bytes[4..6].try_into().unwrap());
        if &bytes[..4] != b"DGP1"
            || bytes[6..8] != [0; 2]
            || proficiency > THRESHOLD
            || u64::from_le_bytes(bytes[8..].try_into().unwrap()) != identity()
        {
            return Err("Unknown dagger study rules.".into());
        }
        Ok(Self {
            enabled: true,
            proficiency,
        })
    }
}
pub fn identity() -> u64 {
    b"own-dagger-study-v1:thf:onion-dagger-bronze-knife:positive-melee+1:cap5:unlock-wasp-sting16:tp1000-min-all-spent:one-strike-impact:poison-v1:recovery60".iter().fold(0xcbf29ce484222325, |h,b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_positive_supported_melee_learns_once_and_context_is_versioned() {
        let career = Career::start_equipped(Job::Thief).unwrap();
        let tp = Tactical::start(career).unwrap();
        let mut study = Study::start(tp, career).unwrap();
        for job in Job::ALL {
            if job != Job::Thief {
                assert!(!study.hit(
                    Career::start_equipped(job).unwrap(),
                    Some(Item::OnionDagger),
                    25
                ));
            }
        }
        for _ in 0..10 {
            assert!(!study.hit(career, None, 25));
            assert!(!study.hit(career, Some(Item::OnionDagger), 0));
            assert!(!study.hit(career, Some(Item::OnionStaff), 25));
        }
        assert_eq!(study.proficiency(), 0);
        for _ in 0..4 {
            assert!(!study.hit(career, Some(Item::OnionDagger), 1));
        }
        assert!(study.hit(career, Some(Item::BronzeKnife), 1));
        assert!(!study.hit(career, Some(Item::BronzeKnife), 99));
        assert_eq!(study.proficiency(), 5);
        assert_eq!(Study::decode(&study.encode()).unwrap(), study);
        for at in [0, 4, 6, 8, 15] {
            let mut bytes = study.encode();
            bytes[at] ^= 255;
            assert!(Study::decode(&bytes).is_err());
        }
        assert!(study.validate_context(Tactical::default(), career).is_err());
        assert!(!Study::default().adopt(Tactical::default(), career));
    }
}
