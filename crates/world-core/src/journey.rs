//! Authored local introduction task, shared by presentation and future authority.
//! Retail quest rules and rewards are not inferred from client data.
pub const GUIDE: u32 = 1;
pub const SCOUT: u32 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Journey {
    #[default]
    Available = 0,
    VisitScout = 1,
    ReturnToGuide = 2,
    Complete = 3,
    HuntRival = 4,
    ReportRival = 5,
    ForestCleared = 6,
}

impl Journey {
    pub fn decode(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Available),
            1 => Some(Self::VisitScout),
            2 => Some(Self::ReturnToGuide),
            3 => Some(Self::Complete),
            4 => Some(Self::HuntRival),
            5 => Some(Self::ReportRival),
            6 => Some(Self::ForestCleared),
            _ => None,
        }
    }
    /// Caller must validate interaction range and visibility before this event.
    pub fn talk(&mut self, npc: u32) {
        *self = crate::content::builtin()
            .expect("validated bundled story")
            .transition(*self, npc, crate::content::Event::Talk)
            .next;
    }
    pub fn target(self) -> Option<u32> {
        crate::content::builtin()
            .expect("validated bundled story")
            .target(self)
    }
    pub fn tokens(self) -> u32 {
        u32::from(self.introduction_complete())
    }
    pub fn introduction_complete(self) -> bool {
        (self as u32) >= Self::Complete as u32
    }
    /// Only a fresh authoritative victory edge can satisfy an accepted hunt.
    pub fn defeated_rival(&mut self) {
        *self = crate::content::builtin()
            .expect("validated bundled story")
            .transition(*self, crate::rival::ID, crate::content::Event::Victory)
            .next;
    }
    pub fn validate_wins(self, wins: u32) -> Result<(), String> {
        if matches!(self, Self::ReportRival | Self::ForestCleared) && wins == 0 {
            Err("Hunt report requires a recorded victory.".into())
        } else {
            Ok(())
        }
    }
    pub fn pages(self, npc: u32) -> Vec<String> {
        crate::content::builtin()
            .expect("validated bundled story")
            .pages(self, npc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hunt_requires_acceptance_and_reports_only_once() {
        let mut task = Journey::Complete;
        task.defeated_rival();
        assert_eq!(task, Journey::Complete);
        task.talk(GUIDE);
        assert_eq!(task.target(), Some(crate::rival::ID));
        task.talk(SCOUT);
        task.talk(GUIDE);
        assert_eq!(task, Journey::HuntRival);
        task.defeated_rival();
        assert_eq!(task, Journey::ReportRival);
        assert_eq!(task.target(), Some(GUIDE));
        task.talk(GUIDE);
        assert_eq!(task, Journey::ForestCleared);
        task.defeated_rival();
        task.talk(GUIDE);
        assert_eq!(task, Journey::ForestCleared);
        assert_eq!(task.tokens(), 1);
        assert!(task.validate_wins(0).is_err());
        assert!(task.validate_wins(1).is_ok());
        for value in 0..=6 {
            assert_eq!(Journey::decode(value).unwrap() as u32, value);
        }
    }
    #[test]
    fn ordered_task_rewards_once_and_rejects_unknown_state() {
        let mut task = Journey::default();
        task.talk(SCOUT);
        task.talk(999);
        assert_eq!(task, Journey::Available);
        task.talk(GUIDE);
        task.talk(GUIDE);
        assert_eq!(task, Journey::VisitScout);
        task.talk(SCOUT);
        assert_eq!(task, Journey::ReturnToGuide);
        assert_eq!(task.tokens(), 0);
        task.talk(GUIDE);
        assert_eq!(task, Journey::Complete);
        assert_eq!(task.tokens(), 1);
        for _ in 0..10 {
            task.talk(GUIDE);
            task.talk(SCOUT);
        }
        assert_eq!(task.tokens(), 1);
        for state in 0..=3 {
            assert_eq!(Journey::decode(state).unwrap() as u32, state);
        }
        assert!(Journey::decode(7).is_none());
        assert!(Journey::decode(u32::MAX).is_none());
    }
}
