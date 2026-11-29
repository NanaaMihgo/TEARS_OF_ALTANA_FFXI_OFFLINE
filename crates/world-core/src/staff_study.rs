//! First staff skill progression. Threshold5 follows the official2008 update;
//! deterministic +1 per positive melee impact and combat damage are authored.
use crate::{
    inventory::Item,
    jobs::{Career, Job},
    tactical::Tactical,
};
pub const RECORD_SIZE: usize = 16;
pub const HEAVY_SWING_ID: u16 = 176;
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

    /// Fresh careers track staff study from zero, without granting learned skills.
    pub fn start(tp: Tactical, career: Career) -> Result<Self, String> {
        let mut state = Self::default();
        if !state.adopt(tp, career) {
            return Err("Starting staff study requires TP and starter equipment rules.".into());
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
    pub(crate) fn adopt(&mut self, tp: Tactical, career: Career) -> bool {
        if self.enabled || !tp.enabled() || !career.equipment_enabled() {
            return false;
        }
        self.enabled = true;
        true
    }
    pub fn starting_job(job: Job) -> bool {
        matches!(job, Job::Monk | Job::WhiteMage | Job::BlackMage)
    }
    /// Supported initial subset, not an exhaustive retail staff-skill job table.
    pub fn supported(career: Career, weapon: Option<Item>) -> bool {
        matches!(
            career.main(),
            Some(Job::Monk | Job::WhiteMage | Job::BlackMage)
        ) && matches!(weapon, Some(Item::OnionStaff | Item::AshStaff))
    }
    pub(crate) fn hit(&mut self, career: Career, weapon: Option<Item>, damage: u16) -> bool {
        let before = self.learned();
        if self.enabled && damage > 0 && Self::supported(career, weapon) {
            self.proficiency = self.proficiency.saturating_add(1).min(THRESHOLD);
        }
        !before && self.learned()
    }
    pub fn validate_context(self, tp: Tactical, career: Career) -> Result<(), String> {
        if self.proficiency > THRESHOLD
            || (!self.enabled && self.proficiency != 0)
            || (self.enabled && (!tp.enabled() || !career.equipment_enabled()))
        {
            return Err("Invalid staff study context.".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        if !self.enabled {
            return [0; RECORD_SIZE];
        }
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(b"STP1");
        b[4..6].copy_from_slice(&self.proficiency.to_le_bytes());
        b[8..].copy_from_slice(&identity().to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid staff study extent.".into());
        }
        if b == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        let proficiency = u16::from_le_bytes(b[4..6].try_into().unwrap());
        if &b[..4] != b"STP1"
            || b[6..8] != [0; 2]
            || proficiency > THRESHOLD
            || u64::from_le_bytes(b[8..].try_into().unwrap()) != identity()
        {
            return Err("Unknown staff study rules.".into());
        }
        Ok(Self {
            enabled: true,
            proficiency,
        })
    }
}
/// Own single-impact model; current normal strike damage, linearly scaled TP.
/// No retail fTP/stat/accuracy/defense calculation is claimed.
pub(crate) fn impact_damage(strike: u16, tp: u16) -> u16 {
    ((u32::from(strike) * u32::from(tp)) / 1000).min(u32::from(u16::MAX)) as u16
}
pub fn identity() -> u64 {
    b"own-staff-study-v1:mnk-whm-blm:onion-ash-staff:positive-melee+1:cap5:unlock-heavy-swing176:tp1000-min-all-spent:one-impact-strike*tp/1000:recovery60".iter().fold(0xcbf29ce484222325,|h,b|(h^u64::from(*b)).wrapping_mul(0x100000001b3))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progression_is_weapon_job_specific_bounded_and_versioned() {
        let career = Career::start_equipped(Job::BlackMage).unwrap();
        let mut tp = Tactical::default();
        assert!(tp.adopt(career));
        let mut study = Study::default();
        assert!(study.adopt(tp, career));
        for job in [Job::Warrior, Job::RedMage, Job::Thief] {
            assert!(!study.hit(
                Career::start_equipped(job).unwrap(),
                Some(Item::OnionStaff),
                20
            ));
        }
        assert!(!study.hit(
            Career::start_equipped(Job::WhiteMage).unwrap(),
            Some(Item::OnionRod),
            20
        ));
        for _ in 0..10 {
            assert!(!study.hit(career, None, 20));
            assert!(!study.hit(career, Some(Item::OnionStaff), 0));
        }
        for _ in 0..4 {
            assert!(!study.hit(career, Some(Item::OnionStaff), 20));
        }
        assert!(!study.learned());
        assert!(study.hit(career, Some(Item::OnionStaff), 1));
        assert!(study.learned());
        assert!(!study.hit(career, Some(Item::AshStaff), 99));
        assert_eq!(study.proficiency(), 5);
        assert_eq!(Study::decode(&study.encode()).unwrap(), study);
        for at in [0, 4, 6, 8] {
            let mut b = study.encode();
            b[at] = 255;
            assert!(Study::decode(&b).is_err());
        }
        assert!(study.validate_context(Tactical::default(), career).is_err());
        assert_eq!(impact_damage(29, 1000), 29);
        assert_eq!(impact_damage(29, 3000), 87);
    }
}
