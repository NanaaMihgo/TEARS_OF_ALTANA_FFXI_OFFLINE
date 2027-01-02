//! Authored repeatable level-75 undead challenge for the owned Qu'Bia area.
//!
//! This module defines the encounter and restart-safe attempt/claim rules used
//! by the ordinary Qu'Bia seal interaction and live area combat authority.
//! Enemy statistics and gil reward are offline-authored and make no retail claim.
use crate::jobs::Career;

pub const AREA: u16 = 206;
pub const ENTRY_ACTOR: u32 = 17_621_586;
pub const CLAIM_GIL: u32 = 2_500;
pub const RECORD_SIZE: usize = 24;
const MAGIC: u32 = 0x3142_5151; // QQB1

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

// Uses only the seven hostile identities already in qubia-play.bin. The final
// skeleton warrior is the authored wave leader; no new actor/model is implied.
pub const WAVES: [Wave; 3] = [
    Wave {
        actors: &[17_620_993, 17_620_994, 17_620_995],
        label: "Bone Watch",
    },
    Wave {
        actors: &[17_620_996, 17_620_997, 17_620_998],
        label: "Crypt Guard",
    },
    Wave {
        actors: &[17_620_999],
        label: "Tomb Sentinel",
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
    pub fn defeated_in_wave(self) -> u8 {
        self.defeated
    }
    pub fn reward_claimed(self) -> bool {
        self.reward_claimed
    }

    /// Requires a cap-75 main job. Does not consume or refill any resource.
    pub fn enter(&mut self, career: Career, area: u16) -> Result<(), &'static str> {
        if area != AREA {
            return Err("The challenge begins at the Qu'Bia battlefield seal");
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

    /// Host-only death report. Wrong-wave and duplicate actor reports do not
    /// advance the attempt. Returns the next wave index, or `None` on clear.
    pub fn defeat(&mut self, actor: u32) -> Result<Option<usize>, &'static str> {
        if self.phase != Phase::Active {
            return Err("No active Qu'Bia attempt");
        }
        let wave = &WAVES[usize::from(self.wave)];
        if !wave.actors.contains(&actor) {
            return Err("Actor is not in the current undead wave");
        }
        let bit = 1u8 << wave.actors.iter().position(|id| *id == actor).unwrap();
        if self.defeated & bit != 0 {
            return Err("Undead wave member already defeated");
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
            return Err("No active Qu'Bia attempt");
        }
        self.phase = Phase::Failed;
        self.wave = 0;
        self.defeated = 0;
        Ok(())
    }

    /// Reward authorization is persisted before the caller grants gil. A
    /// retry is then idempotently refused, including after a save/restart.
    pub fn claim(&mut self) -> Result<u32, &'static str> {
        if self.phase != Phase::Cleared {
            return Err("Clear all three waves before claiming");
        }
        if self.reward_claimed {
            return Err("This attempt's reward was already claimed");
        }
        self.reward_claimed = true;
        Ok(CLAIM_GIL)
    }

    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[0..4].copy_from_slice(&MAGIC.to_le_bytes());
        b[4] = self.phase as u8;
        b[5] = self.wave;
        b[6] = self.defeated;
        b[7] = u8::from(self.reward_claimed);
        b[8..12].copy_from_slice(&self.attempt.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, &'static str> {
        if b.len() != RECORD_SIZE
            || u32::from_le_bytes(b[0..4].try_into().unwrap()) != MAGIC
            || b[12..].iter().any(|x| *x != 0)
        {
            return Err("Unknown Qu'Bia challenge record");
        }
        let phase = match b[4] {
            0 => Phase::Idle,
            1 => Phase::Active,
            2 => Phase::Cleared,
            3 => Phase::Failed,
            _ => return Err("Unknown Qu'Bia challenge phase"),
        };
        let p = Self {
            phase,
            wave: b[5],
            defeated: b[6],
            reward_claimed: b[7] == 1,
            attempt: u32::from_le_bytes(b[8..12].try_into().unwrap()),
        };
        if b[7] > 1 || !p.valid() {
            return Err("Inconsistent Qu'Bia challenge record");
        }
        Ok(p)
    }
    fn valid(self) -> bool {
        match self.phase {
            Phase::Idle => {
                self.attempt == 0 && self.wave == 0 && self.defeated == 0 && !self.reward_claimed
            }
            Phase::Active => {
                self.attempt > 0
                    && usize::from(self.wave) < WAVES.len()
                    && (self.defeated.count_ones() as usize)
                        < WAVES[self.wave as usize].actors.len()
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
        let mut c =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        c.unlock_first_limit_break().unwrap();
        c.unlock_mountains().unwrap();
        c.unlock_crests().unwrap();
        c.unlock_clouds().unwrap();
        c.unlock_stars().unwrap();
        let rules = crate::job_content::rules_for(c).unwrap();
        let xp = c.progress(Job::Warrior, rules).unwrap().total_xp;
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(75)
                .unwrap()
                .saturating_sub(xp)
                .saturating_add(1),
            rules,
        )
        .unwrap();
        c
    }
    #[test]
    fn gated_three_wave_attempt_claim_and_repeat_are_restart_safe() {
        let career = cap75();
        let mut p = Progress::default();
        assert!(p.enter(career, AREA + 1).is_err());
        let low =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        assert_eq!(p.enter(low, AREA), Err("A level 75 main job is required"));
        p.enter(career, AREA).unwrap();
        assert!(p.defeat(WAVES[1].actors[0]).is_err());
        for wave in WAVES {
            for actor in wave.actors {
                p.defeat(*actor).unwrap();
            }
        }
        assert_eq!(p.phase(), Phase::Cleared);
        let mut restored = Progress::decode(&p.encode()).unwrap();
        assert_eq!(restored.claim().unwrap(), CLAIM_GIL);
        assert_eq!(
            Progress::decode(&restored.encode()).unwrap().claim(),
            Err("This attempt's reward was already claimed")
        );
        assert!(restored.enter(career, AREA).is_ok());
        restored.fail().unwrap();
        assert!(restored.enter(career, AREA).is_ok());
    }
}
