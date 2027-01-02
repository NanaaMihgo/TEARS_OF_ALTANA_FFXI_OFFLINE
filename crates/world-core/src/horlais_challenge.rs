//! Repeatable level-75 Orc circuit at Horlais Peak.
//!
//! The activity reuses the six source-bound Orc actors from The Secret Weapon
//! only after that mission is complete. Its independent attempt state prevents
//! repeat claims from changing the story mission's saved progress.
use crate::jobs::Career;

pub const AREA: u16 = 139;
pub const ENTRY_ACTOR: u32 = crate::nation_mission::rank_seven::CIRCLE;
pub const CLAIM_GIL: u32 = 7_500;
pub const RECORD_SIZE: usize = 24;
const MAGIC: u32 = 0x3143_484f; // OHC1

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle = 0,
    Active = 1,
    Cleared = 2,
    Failed = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wave {
    pub actors: &'static [u32],
    pub label: &'static str,
}

pub const WAVES: [Wave; 3] = [
    Wave {
        actors: &[
            crate::nation_mission::rank_seven::ORCS[0],
            crate::nation_mission::rank_seven::ORCS[1],
            crate::nation_mission::rank_seven::ORCS[2],
        ],
        label: "Clan Leaders",
    },
    Wave {
        actors: &[
            crate::nation_mission::rank_seven::ORCS[3],
            crate::nation_mission::rank_seven::ORCS[4],
        ],
        label: "Warmachine Guard",
    },
    Wave {
        actors: &[crate::nation_mission::rank_seven::WYVERN],
        label: "Derakbak's Wyvern",
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    phase: Phase,
    attempt: u32,
    wave: u8,
    defeated: u8,
    reward_claimed: bool,
}
impl Default for Progress {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            attempt: 0,
            wave: 0,
            defeated: 0,
            reward_claimed: false,
        }
    }
}
impl Progress {
    pub fn phase(self) -> Phase {
        self.phase
    }
    pub fn attempt(self) -> u32 {
        self.attempt
    }
    pub fn wave(self) -> usize {
        usize::from(self.wave)
    }
    pub fn reward_claimed(self) -> bool {
        self.reward_claimed
    }

    /// Requires the rank-seven story encounter to be complete and a cap75
    /// main job. Entry never restores resources or recasts.
    pub fn enter(
        &mut self,
        career: Career,
        area: u16,
        secret_weapon_complete: bool,
    ) -> Result<(), &'static str> {
        if area != AREA {
            return Err("The Orc circuit begins at the Horlais Burning Circle");
        }
        if !secret_weapon_complete {
            return Err("Complete The Secret Weapon before challenging the Orc circuit");
        }
        if career.main().is_none() || crate::melee_skills::career_level(career) < 75 {
            return Err("A level 75 main job is required");
        }
        if self.phase == Phase::Active || self.phase == Phase::Cleared && !self.reward_claimed {
            return Err("Finish the current attempt and claim its reward first");
        }
        self.attempt = self
            .attempt
            .checked_add(1)
            .ok_or("Challenge attempt counter exhausted")?;
        self.phase = Phase::Active;
        self.wave = 0;
        self.defeated = 0;
        self.reward_claimed = false;
        Ok(())
    }

    /// Reports only an ordinary, authoritative victory against a current-wave
    /// actor. Duplicate and out-of-wave victories cannot advance the activity.
    pub fn defeat(&mut self, actor: u32) -> Result<Option<usize>, &'static str> {
        if self.phase != Phase::Active {
            return Err("No active Horlais Orc attempt");
        }
        let wave = &WAVES[usize::from(self.wave)];
        let Some(bit_index) = wave.actors.iter().position(|id| *id == actor) else {
            return Err("Actor is not in the current Orc wave");
        };
        let bit = 1u8 << bit_index;
        if self.defeated & bit != 0 {
            return Err("Orc wave member already defeated");
        }
        self.defeated |= bit;
        if self.defeated.count_ones() < wave.actors.len() as u32 {
            return Ok(Some(usize::from(self.wave)));
        }
        self.wave += 1;
        self.defeated = 0;
        if usize::from(self.wave) == WAVES.len() {
            self.phase = Phase::Cleared;
            Ok(None)
        } else {
            Ok(Some(usize::from(self.wave)))
        }
    }

    pub fn fail(&mut self) -> Result<(), &'static str> {
        if self.phase != Phase::Active {
            return Err("No active Horlais Orc attempt");
        }
        self.phase = Phase::Failed;
        self.wave = 0;
        self.defeated = 0;
        Ok(())
    }

    /// Persists the claim before the caller grants gil.
    pub fn claim(&mut self) -> Result<u32, &'static str> {
        if self.phase != Phase::Cleared {
            return Err("Clear all three Orc waves before claiming");
        }
        if self.reward_claimed {
            return Err("This attempt's reward was already claimed");
        }
        self.reward_claimed = true;
        Ok(CLAIM_GIL)
    }

    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(&MAGIC.to_le_bytes());
        b[4] = self.phase as u8;
        b[5] = self.wave;
        b[6] = self.defeated;
        b[7] = u8::from(self.reward_claimed);
        b[8..12].copy_from_slice(&self.attempt.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, &'static str> {
        if b.len() != RECORD_SIZE
            || u32::from_le_bytes(b[..4].try_into().unwrap()) != MAGIC
            || b[12..].iter().any(|v| *v != 0)
        {
            return Err("Unknown Horlais Orc challenge record");
        }
        let phase = match b[4] {
            0 => Phase::Idle,
            1 => Phase::Active,
            2 => Phase::Cleared,
            3 => Phase::Failed,
            _ => return Err("Unknown Horlais Orc challenge phase"),
        };
        let progress = Self {
            phase,
            attempt: u32::from_le_bytes(b[8..12].try_into().unwrap()),
            wave: b[5],
            defeated: b[6],
            reward_claimed: b[7] == 1,
        };
        if b[7] > 1 || !progress.valid() {
            return Err("Inconsistent Horlais Orc challenge record");
        }
        Ok(progress)
    }
    fn valid(self) -> bool {
        match self.phase {
            Phase::Idle => {
                self.attempt == 0 && self.wave == 0 && self.defeated == 0 && !self.reward_claimed
            }
            Phase::Active => {
                self.attempt > 0
                    && usize::from(self.wave) < WAVES.len()
                    && self.defeated.count_ones() < WAVES[self.wave as usize].actors.len() as u32
                    && self.defeated & !((1 << WAVES[self.wave as usize].actors.len()) - 1) == 0
                    && !self.reward_claimed
            }
            Phase::Cleared => {
                self.attempt > 0 && usize::from(self.wave) == WAVES.len() && self.defeated == 0
            }
            Phase::Failed => {
                self.attempt > 0 && self.wave == 0 && self.defeated == 0 && !self.reward_claimed
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::Job;
    fn cap75() -> Career {
        let mut career =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        career.unlock_first_limit_break().unwrap();
        career.unlock_mountains().unwrap();
        career.unlock_crests().unwrap();
        career.unlock_clouds().unwrap();
        career.unlock_stars().unwrap();
        let rules = crate::job_content::rules_for(career).unwrap();
        let xp = career.progress(Job::Warrior, rules).unwrap().total_xp;
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(75)
                    .unwrap()
                    .saturating_sub(xp)
                    .saturating_add(1),
                rules,
            )
            .unwrap();
        career
    }
    #[test]
    fn completed_story_unlocks_saved_waves_retry_and_once_only_claim() {
        let mut progress = Progress::default();
        let career = cap75();
        assert!(progress.enter(career, AREA, false).is_err());
        progress.enter(career, AREA, true).unwrap();
        assert!(progress.defeat(WAVES[1].actors[0]).is_err());
        for wave in WAVES {
            for actor in wave.actors {
                progress.defeat(*actor).unwrap();
            }
        }
        let mut restored = Progress::decode(&progress.encode()).unwrap();
        assert_eq!(restored.claim().unwrap(), CLAIM_GIL);
        assert!(restored.claim().is_err());
        let mut retry = Progress::decode(&restored.encode()).unwrap();
        retry.enter(career, AREA, true).unwrap();
        assert_eq!(retry.attempt(), 2);
        retry.fail().unwrap();
        assert_eq!(
            Progress::decode(&retry.encode()).unwrap().phase(),
            Phase::Failed
        );
    }
}
