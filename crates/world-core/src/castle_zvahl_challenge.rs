//! Source-bound level-75 Demon Knight challenge at Castle Zvahl Keep.
//!
//! The circuit reuses the two owned Keep Demon Knight actors after the Shadow
//! Lord campaign mission. Challenge-only HP and attack scaling makes their
//! three repeated waves a deliberate offline NM-style encounter without
//! changing ordinary Castle populations or claiming a retail NM identity.
use crate::jobs::Career;

pub const AREA: u16 = 162;
pub const ENTRY_ACTOR: u32 = 0x010a_2138; // owned Castle Keep Moogle
pub const DEMON_KNIGHTS: [u32; 2] = [0x010a_2007, 0x010a_20bf];
pub const CLAIM_GIL: u32 = 12_500;
pub const RECORD_SIZE: usize = 24;
const MAGIC: u32 = 0x3143_5a43; // CZC1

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
        actors: &DEMON_KNIGHTS,
        label: "The Keep Gate",
    },
    Wave {
        actors: &DEMON_KNIGHTS,
        label: "The Warded Pair",
    },
    Wave {
        actors: &DEMON_KNIGHTS,
        label: "The Unbound Pair",
    },
];

pub fn accepts_area(area: u16) -> bool {
    area == AREA
}

/// Challenge-only enemy HP multiplier, expressed as an exact integer percent.
pub fn hp_percent(tier: u8) -> Option<u16> {
    [250, 350, 500]
        .get(usize::from(tier.checked_sub(1)?))
        .copied()
}

/// Challenge-only enemy attack multiplier, expressed as an exact integer percent.
pub fn damage_percent(tier: u8) -> Option<u16> {
    [130, 160, 200]
        .get(usize::from(tier.checked_sub(1)?))
        .copied()
}

pub fn scaled_hp(actor: u32, tier: u8, base: u16) -> Option<u16> {
    if !DEMON_KNIGHTS.contains(&actor) {
        return None;
    }
    u16::try_from(u32::from(base) * u32::from(hp_percent(tier)?) / 100).ok()
}

pub fn scaled_damage(actor: u32, tier: u8, base: u16) -> Option<u16> {
    if !DEMON_KNIGHTS.contains(&actor) {
        return None;
    }
    u16::try_from(u32::from(base) * u32::from(damage_percent(tier)?) / 100).ok()
}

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
    pub fn is_current_actor(self, actor: u32) -> bool {
        if self.phase != Phase::Active {
            return false;
        }
        WAVES[self.wave()]
            .actors
            .iter()
            .position(|id| *id == actor)
            .is_some_and(|index| self.defeated & (1 << index) == 0)
    }

    pub fn enter(
        &mut self,
        career: Career,
        area: u16,
        shadow_lord_complete: bool,
    ) -> Result<(), &'static str> {
        if !accepts_area(area) {
            return Err("The Demon Knight circuit begins inside Castle Zvahl Keep");
        }
        if !shadow_lord_complete {
            return Err("Complete The Shadow Lord before challenging the Demon Knight circuit");
        }
        if career.main().is_none() || crate::melee_skills::career_level(career) < 75 {
            return Err("A level 75 main job is required");
        }
        if self.phase == Phase::Active || self.phase == Phase::Cleared && !self.reward_claimed {
            return Err("Finish the current circuit and claim its reward first");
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

    pub fn defeat(&mut self, actor: u32) -> Result<Option<usize>, &'static str> {
        if self.phase != Phase::Active {
            return Err("No active Castle Zvahl circuit");
        }
        let wave = &WAVES[self.wave()];
        let Some(bit_index) = wave.actors.iter().position(|id| *id == actor) else {
            return Err("Actor is not in the current Demon Knight wave");
        };
        let bit = 1u8 << bit_index;
        if self.defeated & bit != 0 {
            return Err("Demon Knight already defeated in this wave");
        }
        self.defeated |= bit;
        if self.defeated.count_ones() < wave.actors.len() as u32 {
            return Ok(Some(self.wave()));
        }
        self.wave += 1;
        self.defeated = 0;
        if self.wave() == WAVES.len() {
            self.phase = Phase::Cleared;
            Ok(None)
        } else {
            Ok(Some(self.wave()))
        }
    }

    pub fn fail(&mut self) -> Result<(), &'static str> {
        if self.phase != Phase::Active {
            return Err("No active Castle Zvahl circuit");
        }
        self.phase = Phase::Failed;
        self.wave = 0;
        self.defeated = 0;
        Ok(())
    }

    pub fn claim(&mut self) -> Result<u32, &'static str> {
        if self.phase != Phase::Cleared {
            return Err("Clear all three Demon Knight waves before claiming");
        }
        if self.reward_claimed {
            return Err("This circuit's reward was already claimed");
        }
        self.reward_claimed = true;
        Ok(CLAIM_GIL)
    }

    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut bytes = [0; RECORD_SIZE];
        bytes[..4].copy_from_slice(&MAGIC.to_le_bytes());
        bytes[4] = self.phase as u8;
        bytes[5] = self.wave;
        bytes[6] = self.defeated;
        bytes[7] = u8::from(self.reward_claimed);
        bytes[8..12].copy_from_slice(&self.attempt.to_le_bytes());
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() != RECORD_SIZE
            || u32::from_le_bytes(bytes[..4].try_into().unwrap()) != MAGIC
            || bytes[12..].iter().any(|byte| *byte != 0)
        {
            return Err("Unknown Castle Zvahl challenge record");
        }
        let phase = match bytes[4] {
            0 => Phase::Idle,
            1 => Phase::Active,
            2 => Phase::Cleared,
            3 => Phase::Failed,
            _ => return Err("Unknown Castle Zvahl challenge phase"),
        };
        let progress = Self {
            phase,
            attempt: u32::from_le_bytes(bytes[8..12].try_into().unwrap()),
            wave: bytes[5],
            defeated: bytes[6],
            reward_claimed: bytes[7] == 1,
        };
        if bytes[7] > 1 || !progress.valid() {
            return Err("Inconsistent Castle Zvahl challenge record");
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
                    && self.wave() < WAVES.len()
                    && self.defeated.count_ones() < WAVES[self.wave()].actors.len() as u32
                    && self.defeated & !((1 << WAVES[self.wave()].actors.len()) - 1) == 0
                    && !self.reward_claimed
            }
            Phase::Cleared => self.attempt > 0 && self.wave() == WAVES.len() && self.defeated == 0,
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
    fn shadow_lord_gate_surge_waves_retry_and_claim_roundtrip() {
        let career = cap75();
        let mut progress = Progress::default();
        assert!(progress.enter(career, AREA, false).is_err());
        progress.enter(career, AREA, true).unwrap();
        assert!(progress.defeat(0x010a_1014).is_err());
        for wave in WAVES {
            for actor in wave.actors {
                progress.defeat(*actor).unwrap();
            }
        }
        let mut restored = Progress::decode(&progress.encode()).unwrap();
        assert_eq!(restored.phase(), Phase::Cleared);
        assert_eq!(restored.claim().unwrap(), CLAIM_GIL);
        assert!(restored.claim().is_err());
        restored.enter(career, AREA, true).unwrap();
        restored.fail().unwrap();
        assert_eq!(
            Progress::decode(&restored.encode()).unwrap().phase(),
            Phase::Failed
        );
    }
}
