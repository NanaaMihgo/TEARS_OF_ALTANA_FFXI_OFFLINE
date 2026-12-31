//! The Warrior and Monk trait record: whether those jobs' traits count yet,
//! and the Virus status, whose ticks it keeps. What each trait is worth is in
//! [`crate::trait_book`]; the text below is only the record's identity.
use crate::jobs::Career;

/// The rules text the saved records carry the fingerprint of. Its tiers are
/// no longer read.
pub const SOURCE: &str = include_str!("../content/campaign/job-traits.txt");
/// Independent appended trait context. Never widens the JAB/JAH/JAM/FAL/MED
/// extents; trait state itself is derived from the career, so only adoption is
/// recorded here.
pub const RECORD_SIZE: usize = 64;

pub fn identity() -> u64 {
    let mut bytes = b"own-job-traits-v1".to_vec();
    bytes.extend(SOURCE.as_bytes());
    crate::area::fingerprint(&bytes)
}

/// `base` raised by `percent`. Saturates at `u16::MAX`.
pub fn scale_up(base: u16, percent: u16) -> u16 {
    ((u32::from(base) * u32::from(100 + percent)) / 100).min(u32::from(u16::MAX)) as u16
}

/// `value` reduced by `percent`. Never returns more than `value`.
pub fn reduce(value: u16, percent: u16) -> u16 {
    ((u32::from(value) * u32::from(100u16.saturating_sub(percent.min(100)))) / 100) as u16
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context {
    enabled: bool,
    /// Player/companion Virus ticks, persisted in the same TRT1 extent so the
    /// status survives Continue without widening any other pack's bytes.
    virus: [u16; ACTORS],
}

/// Actors the trait record covers: the player plus six companions.
pub const ACTORS: usize = 7;
/// Authored offline Virus policy. The content table carries the same numbers in
/// its virus policy line and `virus_policy_matches_the_table` keeps them in step.
pub const VIRUS_DURATION: u16 = 1800;
pub const VIRUS_MAX: u16 = VIRUS_DURATION;
/// Player healing is halved while Virus holds. Authored approximation.
pub const VIRUS_HEAL_PENALTY: u16 = 50;

impl Context {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    /// Remaining Virus ticks for an actor, 0 when clear or out of range.
    pub fn virus(self, actor: u8) -> u16 {
        self.virus.get(usize::from(actor)).copied().unwrap_or(0)
    }
    /// Applies Virus ticks, clamped to the authored maximum. A pack that was never
    /// adopted keeps no status and reports 0 so a caller cannot leak state.
    pub fn apply_virus(&mut self, actor: u8, ticks: u16) -> u16 {
        if !self.enabled || usize::from(actor) >= ACTORS {
            return 0;
        }
        let applied = ticks.min(VIRUS_MAX);
        let slot = &mut self.virus[usize::from(actor)];
        *slot = (*slot).max(applied);
        *slot
    }
    pub fn clear_virus(&mut self, actor: u8) {
        if let Some(slot) = self.virus.get_mut(usize::from(actor)) {
            *slot = 0;
        }
    }
    /// Decrements every active Virus once and returns the remaining ticks.
    pub fn tick_virus(&mut self) -> [u16; ACTORS] {
        for v in &mut self.virus {
            *v = v.saturating_sub(1);
        }
        self.virus
    }
    /// Adoption requires the campaign trait pack; it grants no level, item or
    /// trait by itself.
    pub fn adopt(&mut self, c: Career, ready: bool) -> Result<bool, String> {
        if !ready || !crate::campaign::nation_play(c.campaign()) {
            return Err("Job traits require the complete San d'Oria campaign pack".into());
        }
        let changed = !self.enabled;
        self.enabled = true;
        Ok(changed)
    }
    pub fn validate(self, c: Career, ready: bool) -> Result<(), String> {
        if self.enabled {
            let mut check = Self::default();
            check.adopt(c, ready)?;
        } else if self.virus.iter().any(|v| *v != 0) {
            return Err("Unadopted job traits retain Virus; preserve save".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.enabled {
            b[..4].copy_from_slice(b"TRT1");
            b[4..8].copy_from_slice(&1u32.to_le_bytes());
            b[8..16].copy_from_slice(&identity().to_le_bytes());
            for (i, v) in self.virus.iter().enumerate() {
                b[16 + i * 2..18 + i * 2].copy_from_slice(&v.to_le_bytes());
            }
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown job-trait context extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"TRT1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[16 + ACTORS * 2..].iter().any(|v| *v != 0)
        {
            return Err("Unknown job-trait revision/padding; preserve save".into());
        }
        let virus = std::array::from_fn(|i| {
            let at = 16 + i * 2;
            u16::from_le_bytes(b[at..at + 2].try_into().unwrap())
        });
        if virus.iter().any(|v| *v > VIRUS_MAX) {
            return Err("Job-trait Virus out of range; preserve save".into());
        }
        Ok(Self {
            enabled: true,
            virus,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::Job;

    #[test]
    fn the_record_round_trips_and_keeps_its_identity() {
        let c =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        let mut ctx = Context::default();
        assert_eq!(ctx.apply_virus(0, 60), 0, "not started");
        assert!(ctx.adopt(c, true).unwrap());
        assert_eq!(ctx.apply_virus(0, u16::MAX), VIRUS_MAX);
        assert_eq!(Context::decode(&ctx.encode()).unwrap(), ctx);
        assert_eq!(
            Context::decode(&[0; RECORD_SIZE]).unwrap(),
            Context::default()
        );
        let mut bad = ctx.encode();
        bad[60] = 1;
        assert!(Context::decode(&bad).is_err());
        assert_eq!(
            (scale_up(100, 15), reduce(100, 15), reduce(100, 200)),
            (115, 85, 0)
        );
    }
}
