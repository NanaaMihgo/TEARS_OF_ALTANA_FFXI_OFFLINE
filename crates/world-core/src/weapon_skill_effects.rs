//! Local, bounded player-produced Shield Break Evasion Down. Empty is exactly
//! zero; adoption lives independently in weapon_skills::Context.
pub mod expanded;
use crate::weapon_skills::{self, Context};
pub const RECORD_SIZE: usize = 128;
pub const CAPACITY: usize = 12;
pub const MAX_TICKS: u16 = 18000;
/// The authored evasion-down this field applies while it holds.
pub const EVASION_DOWN: u16 = 40;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Entry {
    target: u32,
    ticks: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    scene: u64,
    population: u64,
    entries: [Entry; CAPACITY],
}
pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"ffxi-weapon-skill-effects-v1\0".as_slice(),
            &weapon_skills::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
impl Field {
    pub fn is_empty(self) -> bool {
        self.entries.iter().all(|e| e.target == 0)
    }
    /// re770: relabel a held table from population `before` to `after` of
    /// the same scene, for an in-place additive growth (the caller proves
    /// `after` keeps every actor of `before` with its id, so every target
    /// still names the same body). Empty stays empty; another world refuses.
    pub fn rebind_population(&mut self, scene: u64, before: u64, after: u64) -> Result<(), String> {
        if self.is_empty() {
            return Ok(());
        }
        if after == 0 || self.scene != scene || self.population != before {
            return Err(
                "Weapon skill effect rebinding needs its own predecessor population".into(),
            );
        }
        self.population = after;
        Ok(())
    }
    pub fn remaining(self, target: u32) -> u16 {
        self.entries
            .iter()
            .find(|e| e.target == target && target != 0)
            .map_or(0, |e| e.ticks)
    }
    pub fn evasion_down(self, target: u32) -> u16 {
        if self.remaining(target) > 0 {
            EVASION_DOWN
        } else {
            0
        }
    }
    pub fn apply(
        &mut self,
        target: u32,
        ticks: u16,
        scene: u64,
        population: u64,
    ) -> Result<bool, String> {
        if target == 0 || ticks == 0 || ticks > MAX_TICKS {
            return Err("Invalid weapon skill effect target/duration".into());
        }
        if !self.is_empty() && (self.scene != scene || self.population != population) {
            return Err("Weapon skill effect belongs to another population".into());
        }
        let current = self.remaining(target);
        if current >= ticks {
            return Ok(false);
        }
        let index = self
            .entries
            .iter()
            .position(|e| e.target == target)
            .or_else(|| self.entries.iter().position(|e| e.target == 0))
            .ok_or("Weapon skill effect capacity exhausted")?;
        let mut next = *self;
        next.scene = scene;
        next.population = population;
        next.entries[index] = Entry { target, ticks };
        next.canonicalize();
        *self = next;
        Ok(true)
    }
    fn canonicalize(&mut self) {
        self.entries.sort_by_key(|e| {
            if e.target == 0 {
                u64::MAX
            } else {
                u64::from(e.target)
            }
        });
        if self.is_empty() {
            *self = Self::default()
        }
    }
    pub fn tick(&mut self) {
        for e in &mut self.entries {
            e.ticks = e.ticks.saturating_sub(1);
            if e.ticks == 0 {
                *e = Entry::default()
            }
        }
        self.canonicalize()
    }
    pub fn remove(&mut self, target: u32) {
        for e in &mut self.entries {
            if e.target == target {
                *e = Entry::default()
            }
        }
        self.canonicalize()
    }
    pub fn retain(&mut self, targets: &[u32]) {
        for e in &mut self.entries {
            if !targets.contains(&e.target) {
                *e = Entry::default()
            }
        }
        self.canonicalize()
    }
    pub fn clear(&mut self) {
        *self = Self::default()
    }
    pub fn validate(
        self,
        context: Context,
        scene: u64,
        population: u64,
        allowed: &[u32],
    ) -> Result<(), String> {
        if self.is_empty() {
            if self != Self::default() {
                return Err("Noncanonical empty weapon skill effects".into());
            }
            return Ok(());
        }
        weapon_skills::validate_definition()?;
        if !context.enabled() || self.scene != scene || self.population != population {
            return Err("Weapon skill effect context/scene/population mismatch".into());
        }
        let mut prior = 0;
        let mut empty = false;
        for e in self.entries {
            if e.target == 0 {
                if e.ticks != 0 {
                    return Err("Orphan weapon skill effect duration".into());
                }
                empty = true;
                continue;
            }
            if empty
                || e.target <= prior
                || e.ticks == 0
                || e.ticks > MAX_TICKS
                || !allowed.contains(&e.target)
            {
                return Err(
                    "Unknown/duplicate/retired weapon skill effect target or duration".into(),
                );
            }
            prior = e.target;
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.is_empty() {
            assert_eq!(self, Self::default(), "Noncanonical empty effects");
            return b;
        }
        b[..4].copy_from_slice(b"WSE1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16..24].copy_from_slice(&self.scene.to_le_bytes());
        b[24..32].copy_from_slice(&self.population.to_le_bytes());
        for (e, row) in self
            .entries
            .into_iter()
            .zip(b[32..].as_chunks_mut::<8>().0.iter_mut())
        {
            row[..4].copy_from_slice(&e.target.to_le_bytes());
            row[4..6].copy_from_slice(&e.ticks.to_le_bytes())
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown weapon skill effect extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        weapon_skills::validate_definition()?;
        if &b[..4] != b"WSE1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
        {
            return Err("Unknown weapon skill effect source/revision".into());
        }
        let mut f = Self {
            scene: u64::from_le_bytes(b[16..24].try_into().unwrap()),
            population: u64::from_le_bytes(b[24..32].try_into().unwrap()),
            ..Self::default()
        };
        let mut prior = 0;
        let mut empty = false;
        for (e, row) in f.entries.iter_mut().zip(b[32..].as_chunks::<8>().0.iter()) {
            if row[6..] != [0; 2] {
                return Err("Unknown weapon skill effect padding".into());
            }
            *e = Entry {
                target: u32::from_le_bytes(row[..4].try_into().unwrap()),
                ticks: u16::from_le_bytes(row[4..6].try_into().unwrap()),
            };
            if e.target == 0 {
                if e.ticks != 0 {
                    return Err("Orphan effect duration".into());
                }
                empty = true;
                continue;
            }
            if empty || e.target <= prior || e.ticks == 0 || e.ticks > MAX_TICKS {
                return Err("Noncanonical weapon skill effect entries".into());
            }
            prior = e.target;
        }
        if f.is_empty() {
            return Err("Nonzero header for empty effects".into());
        }
        Ok(f)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// re770: an additive population growth relabels held effects exactly.
    #[test]
    fn weapon_skill_effects_rebind_only_their_own_population() {
        let mut f = Field::default();
        f.rebind_population(7, 9, 10).unwrap();
        assert_eq!(f, Field::default());
        f.apply(30, 10800, 7, 9).unwrap();
        let held = f;
        assert!(f.rebind_population(8, 9, 10).is_err());
        assert!(f.rebind_population(7, 8, 10).is_err());
        assert_eq!(f, held);
        f.rebind_population(7, 9, 10).unwrap();
        assert_eq!(f.remaining(30), 10800);
        assert!(f.apply(30, 10900, 7, 9).is_err());
        assert!(f.apply(30, 10900, 7, 10).unwrap());
    }
    #[test]
    fn weapon_skills_effects_exact_codec_population_capacity_and_zero_expiry() {
        let mut f = Field::default();
        assert_eq!(f.encode(), [0; 128]);
        f.apply(30, 10800, 7, 9).unwrap();
        f.apply(10, 5400, 7, 9).unwrap();
        assert_eq!(f.evasion_down(30), 40);
        assert_eq!(f.evasion_down(20), 0);
        assert!(!f.apply(30, 5000, 7, 9).unwrap());
        assert_eq!(f.remaining(30), 10800);
        let b = f.encode();
        assert_eq!(Field::decode(&b).unwrap(), f);
        assert_eq!(u32::from_le_bytes(b[32..36].try_into().unwrap()), 10);
        let before = f;
        assert!(f.apply(40, 8000, 8, 9).is_err());
        assert_eq!(f, before);
        for at in [0, 4, 8, 38] {
            let mut bad = b;
            bad[at] ^= 1;
            assert!(Field::decode(&bad).is_err());
        }
        let mut duplicate = b;
        duplicate[40..44].copy_from_slice(&10u32.to_le_bytes());
        assert!(Field::decode(&duplicate).is_err());
        let mut orphan = b;
        orphan[32..36].fill(0);
        assert!(Field::decode(&orphan).is_err());
        assert!(f.validate(Context::default(), 7, 9, &[10, 30]).is_err());
        f.retain(&[30]);
        assert_eq!(f.remaining(10), 0);
        f.remove(30);
        assert_eq!(f.encode(), [0; 128]);
        for id in 1..=12 {
            f.apply(id, 1, 7, 9).unwrap();
        }
        let full = f;
        assert!(f.apply(99, 1, 7, 9).is_err());
        assert_eq!(f, full);
        f.tick();
        assert_eq!(f, Field::default());
    }
    #[test]
    fn weapon_skills_effects_reject_future_extent_padding_and_noncanonical_empty() {
        assert!(Field::decode(&[0; 127]).is_err());
        let mut f = Field::default();
        f.apply(7, 18000, 0, 0).unwrap();
        let b = f.encode();
        for ticks in [0, 18001, u16::MAX] {
            let mut bad = b;
            bad[36..38].copy_from_slice(&ticks.to_le_bytes());
            assert!(Field::decode(&bad).is_err());
        }
        let mut bad = b;
        bad[32..].fill(0);
        assert!(Field::decode(&bad).is_err());
        assert!(f.apply(0, 1, 0, 0).is_err());
        assert!(f.apply(8, 18001, 0, 0).is_err());
        f.clear();
        assert_eq!(f.encode(), [0; 128]);
    }
}
