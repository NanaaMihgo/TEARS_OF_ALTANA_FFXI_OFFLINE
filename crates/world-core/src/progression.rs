//! Independently authored training progression, not retail job/EXP tables.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub wins: u32,
}
impl Progress {
    pub fn validate(self) -> Result<(), String> {
        if self.wins > 1_000_000 {
            return Err("Invalid training win count.".into());
        }
        Ok(())
    }
    pub fn xp(self) -> u32 {
        (u64::from(self.wins) * 25).min(900) as u32
    }
    pub fn level(self) -> u16 {
        1 + (self.xp() / 100) as u16
    }
    pub fn damage_bonus(self) -> u16 {
        self.level() - 1
    }
    pub fn win(&mut self) {
        self.wins = self.wins.saturating_add(1).min(1_000_000);
    }
    pub fn label(self) -> String {
        if self.level() == 10 {
            format!(
                "Training Lv 10 (max) | XP {}/900 | Wins {}",
                self.xp(),
                self.wins
            )
        } else {
            format!(
                "Training Lv {} | XP {}/{} | Wins {}",
                self.level(),
                self.xp(),
                u32::from(self.level()) * 100,
                self.wins
            )
        }
    }
    pub fn encode(self) -> [u8; 16] {
        let mut bytes = [0; 16];
        bytes[..4].copy_from_slice(&self.wins.to_le_bytes());
        bytes[4..8].copy_from_slice(&self.xp().to_le_bytes());
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != 16 || bytes[8..] != [0; 8] {
            return Err("Invalid training record size/reserved bytes.".into());
        }
        let p = Self {
            wins: u32::from_le_bytes(bytes[..4].try_into().unwrap()),
        };
        p.validate()?;
        if u32::from_le_bytes(bytes[4..8].try_into().unwrap()) != p.xp() {
            return Err("Training XP/wins disagree.".into());
        }
        Ok(p)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn levels_rewards_cap_and_canonical_record() {
        let mut p = Progress::default();
        for wins in 0..=40 {
            assert_eq!(p.wins, wins);
            assert_eq!(p.xp(), (wins * 25).min(900));
            assert_eq!(p.level(), 1 + ((wins * 25).min(900) / 100) as u16);
            assert_eq!(Progress::decode(&p.encode()).unwrap(), p);
            p.win();
        }
        p.wins = 1_000_000;
        p.win();
        assert_eq!(p.wins, 1_000_000);
        let mut bytes = p.encode();
        bytes[4] = 0;
        assert!(Progress::decode(&bytes).is_err());
        let mut bytes = p.encode();
        bytes[8] = 1;
        assert!(Progress::decode(&bytes).is_err());
        p.wins = u32::MAX;
        assert!(p.validate().is_err());
    }
}
