//! The White Mage, Black Mage, Red Mage and Thief trait record: whether those
//! jobs' traits count yet, and the Petrify and Gravity statuses, whose ticks
//! it keeps. What each trait is worth is in [`crate::trait_book`]; the text
//! below is only the record's identity.
use crate::jobs::Career;

/// The rules text the saved records carry the fingerprint of. Its tiers are
/// no longer read.
pub const SOURCE: &str = include_str!("../content/campaign/job-traits-extra.txt");
/// Independent appended trait extension. Never widens the frozen TRT1 WAR/MNK
/// trait extent or any JAB/JAH/JAM extent.
pub const EXTRA_RECORD_SIZE: usize = 64;
pub const ACTORS: usize = 7;

pub const PETRIFY_DURATION: u16 = 900;
pub const PETRIFY_MAX: u16 = PETRIFY_DURATION;
pub const GRAVITY_DURATION: u16 = 1800;
pub const GRAVITY_MAX: u16 = GRAVITY_DURATION;
/// The pulse an older record counted Auto Regen with.
const OLD_REGEN_PERIOD: u16 = 60;
/// ConserveMP halves the cast's MP cost when it procs.
pub const CONSERVE_MP_PERCENT: u16 = 50;

pub fn identity() -> u64 {
    let mut bytes = b"own-job-traits-extra-v1".to_vec();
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
    petrify: [u16; ACTORS],
    gravity: [u16; ACTORS],
}

impl Context {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn adopt(&mut self, c: Career, ready: bool) -> Result<bool, String> {
        if !ready || !crate::campaign::nation_play(c.campaign()) {
            return Err("Job traits extra require the complete San d'Oria campaign pack".into());
        }
        let changed = !self.enabled;
        self.enabled = true;
        Ok(changed)
    }
    pub fn validate(self, c: Career, ready: bool) -> Result<(), String> {
        if self.enabled {
            let mut check = Self::default();
            check.adopt(c, ready)?;
        } else if self.petrify.iter().chain(&self.gravity).any(|v| *v != 0) {
            return Err("Unadopted job traits extra retain state; preserve save".into());
        }
        Ok(())
    }
    pub fn petrify(self, actor: u8) -> u16 {
        self.petrify.get(usize::from(actor)).copied().unwrap_or(0)
    }
    pub fn gravity(self, actor: u8) -> u16 {
        self.gravity.get(usize::from(actor)).copied().unwrap_or(0)
    }
    pub fn petrified(self, actor: u8) -> bool {
        self.petrify(actor) > 0
    }
    pub fn slowed(self, actor: u8) -> bool {
        self.gravity(actor) > 0
    }
    pub fn apply_petrify(&mut self, actor: u8, ticks: u16) -> u16 {
        if !self.enabled || usize::from(actor) >= ACTORS {
            return 0;
        }
        let applied = ticks.min(PETRIFY_MAX);
        let slot = &mut self.petrify[usize::from(actor)];
        *slot = (*slot).max(applied);
        *slot
    }
    pub fn apply_gravity(&mut self, actor: u8, ticks: u16) -> u16 {
        if !self.enabled || usize::from(actor) >= ACTORS {
            return 0;
        }
        let applied = ticks.min(GRAVITY_MAX);
        let slot = &mut self.gravity[usize::from(actor)];
        *slot = (*slot).max(applied);
        *slot
    }
    pub fn clear_petrify(&mut self, actor: u8) {
        if let Some(slot) = self.petrify.get_mut(usize::from(actor)) {
            *slot = 0;
        }
    }
    pub fn clear_gravity(&mut self, actor: u8) {
        if let Some(slot) = self.gravity.get_mut(usize::from(actor)) {
            *slot = 0;
        }
    }
    /// Decrements every status once and returns the player's remaining pair.
    pub fn tick_statuses(&mut self) -> (u16, u16) {
        for v in &mut self.petrify {
            *v = v.saturating_sub(1);
        }
        for v in &mut self.gravity {
            *v = v.saturating_sub(1);
        }
        (self.petrify[0], self.gravity[0])
    }
    pub fn encode(self) -> [u8; EXTRA_RECORD_SIZE] {
        let mut b = [0; EXTRA_RECORD_SIZE];
        if self.enabled {
            b[..4].copy_from_slice(b"TRT2");
            b[4..8].copy_from_slice(&1u32.to_le_bytes());
            b[8..16].copy_from_slice(&identity().to_le_bytes());
            for (i, v) in self.petrify.iter().enumerate() {
                b[16 + i * 2..18 + i * 2].copy_from_slice(&v.to_le_bytes());
            }
            for (i, v) in self.gravity.iter().enumerate() {
                b[30 + i * 2..32 + i * 2].copy_from_slice(&v.to_le_bytes());
            }
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != EXTRA_RECORD_SIZE {
            return Err("Unknown job-trait-extra context extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"TRT2"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[46..].iter().any(|v| *v != 0)
        {
            return Err("Unknown job-trait-extra revision/padding; preserve save".into());
        }
        let pair = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        let petrify = std::array::from_fn(|i| pair(16 + i * 2));
        let gravity = std::array::from_fn(|i| pair(30 + i * 2));
        if petrify.iter().any(|v| *v > PETRIFY_MAX)
            || gravity.iter().any(|v| *v > GRAVITY_MAX)
            || pair(44) >= OLD_REGEN_PERIOD
        {
            return Err("Job-trait-extra status out of range; preserve save".into());
        }
        Ok(Self {
            enabled: true,
            petrify,
            gravity,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::Job;

    #[test]
    fn the_record_round_trips_and_older_pulses_load() {
        let c = Career::start_campaign_encounters(Job::Thief, crate::campaign::Campaign::SanDoria)
            .unwrap();
        let mut ctx = Context::default();
        assert_eq!(ctx.apply_petrify(0, 60), 0, "not started");
        assert!(ctx.adopt(c, true).unwrap());
        assert_eq!(ctx.apply_petrify(0, u16::MAX), PETRIFY_MAX);
        assert_eq!(ctx.apply_gravity(1, 30), 30);
        assert!(ctx.petrified(0) && ctx.slowed(1) && !ctx.slowed(0));
        let b = ctx.encode();
        assert_eq!(Context::decode(&b).unwrap(), ctx);
        // An older record's Auto Regen pulse is read and dropped.
        let mut old = b;
        old[44] = 59;
        assert_eq!(Context::decode(&old).unwrap(), ctx);
        old[44] = 60;
        assert!(Context::decode(&old).is_err());
        let mut bad = b;
        bad[50] = 1;
        assert!(Context::decode(&bad).is_err());
    }
}
