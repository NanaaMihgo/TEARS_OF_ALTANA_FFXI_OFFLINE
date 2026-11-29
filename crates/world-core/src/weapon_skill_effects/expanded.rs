//! Checked native Shield Break capacity; legacy rows remain authoritative.
use super::{Context, Entry, Field, EVASION_DOWN, MAX_TICKS};
use std::sync::Arc;
pub const CAPACITY: usize = 128;
pub const EXTRA: usize = CAPACITY - super::CAPACITY;
pub const RECORD_SIZE: usize = 64 + EXTRA * 8;
const MAGIC: &[u8; 8] = b"FFXIWSX1";
const POLICY: &str = "ws-overflow1:128-native:legacy12:116x8:header64:lane-stable:duration-refresh:one-tick:used-world-history:cow";
pub fn identity() -> u64 {
    crate::area::fingerprint(&[POLICY.as_bytes(), &super::identity().to_le_bytes()].concat())
}
pub fn validate_definition() -> Result<(), String> {
    crate::weapon_skills::validate_definition()?;
    if super::CAPACITY != 12 || EXTRA != 116 || RECORD_SIZE != 992 {
        return Err("Weapon skill overflow policy dimensions changed".into());
    }
    Ok(())
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Data {
    world: Option<(u64, u64)>,
    rows: Vec<Entry>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overflow {
    data: Arc<Data>,
}
fn ordered(rows: &[Entry], dense: bool) -> bool {
    let mut prior = 0;
    let mut ended = false;
    for row in rows {
        if row.target == 0 {
            if dense || row.ticks != 0 {
                return false;
            }
            ended = true;
        } else {
            if ended || row.target <= prior || row.ticks == 0 || row.ticks > MAX_TICKS {
                return false;
            }
            prior = row.target;
        }
    }
    true
}
impl Overflow {
    pub fn used(&self) -> bool {
        self.data.world.is_some()
    }
    pub fn count(&self) -> usize {
        self.data.rows.len()
    }
    fn check(&self, legacy: &Field) -> Result<(), String> {
        validate_definition()?;
        if self.count() > EXTRA
            || !ordered(&self.data.rows, true)
            || !ordered(&legacy.entries, false)
            || (!self.used() && !self.data.rows.is_empty())
            || (legacy.is_empty() && *legacy != Field::default())
        {
            return Err("Noncanonical combined weapon skill effects".into());
        }
        if !legacy.is_empty()
            && self
                .data
                .world
                .is_some_and(|w| w != (legacy.scene, legacy.population))
        {
            return Err("Weapon skill overflow belongs to another world".into());
        }
        if self
            .data
            .rows
            .iter()
            .any(|r| legacy.entries.iter().any(|e| e.target == r.target))
        {
            return Err("Weapon skill effect duplicates a legacy target".into());
        }
        Ok(())
    }
    fn binding(&self, legacy: &Field, world: (u64, u64)) -> Result<(), String> {
        self.check(legacy)?;
        if self.data.world.is_some_and(|w| w != world)
            || (!legacy.is_empty() && (legacy.scene, legacy.population) != world)
        {
            return Err("Combined weapon skill effect world mismatch".into());
        }
        Ok(())
    }
    pub fn remaining(&self, legacy: &Field, target: u32) -> u16 {
        self.data
            .rows
            .iter()
            .find(|r| r.target == target)
            .map_or_else(|| legacy.remaining(target), |r| r.ticks)
    }
    pub fn evasion_down(&self, legacy: &Field, target: u32) -> u16 {
        if self.remaining(legacy, target) > 0 {
            EVASION_DOWN
        } else {
            0
        }
    }
    pub fn apply(
        &mut self,
        legacy: &mut Field,
        target: u32,
        ticks: u16,
        scene: u64,
        population: u64,
    ) -> Result<bool, String> {
        self.binding(legacy, (scene, population))?;
        if target == 0 || ticks == 0 || ticks > MAX_TICKS {
            return Err("Invalid combined weapon skill effect".into());
        }
        if self.remaining(legacy, target) >= ticks {
            return Ok(false);
        }
        if let Some(index) = self.data.rows.iter().position(|r| r.target == target) {
            Arc::make_mut(&mut self.data).rows[index].ticks = ticks;
            return Ok(true);
        }
        if legacy
            .entries
            .iter()
            .any(|r| r.target == target || r.target == 0)
        {
            return legacy.apply(target, ticks, scene, population);
        }
        if self.count() == EXTRA {
            return Err("Weapon skill effect union exceeds128".into());
        }
        crate::enemies::builtin()?.actor(target)?;
        let data = Arc::make_mut(&mut self.data);
        data.world = Some((scene, population));
        data.rows.push(Entry { target, ticks });
        data.rows.sort_by_key(|r| r.target);
        Ok(true)
    }
    pub fn tick(&mut self, legacy: &mut Field) -> Result<(), String> {
        self.check(legacy)?;
        legacy.tick();
        let data = Arc::make_mut(&mut self.data);
        for row in &mut data.rows {
            row.ticks -= 1;
        }
        data.rows.retain(|r| r.ticks > 0);
        Ok(())
    }
    pub fn remove(&mut self, legacy: &mut Field, target: u32) -> Result<(), String> {
        self.check(legacy)?;
        legacy.remove(target);
        Arc::make_mut(&mut self.data)
            .rows
            .retain(|r| r.target != target);
        Ok(())
    }
    pub fn retain(&mut self, legacy: &mut Field, targets: &[u32]) -> Result<(), String> {
        self.check(legacy)?;
        legacy.retain(targets);
        Arc::make_mut(&mut self.data)
            .rows
            .retain(|r| targets.contains(&r.target));
        Ok(())
    }
    /// Explicit departure: clear both worlds, including used-empty provenance.
    pub fn clear(&mut self, legacy: &mut Field) {
        legacy.clear();
        *self = Self::default();
    }
    pub fn validate(
        &self,
        legacy: &Field,
        context: Context,
        scene: u64,
        population: u64,
        allowed: &[u32],
    ) -> Result<(), String> {
        self.binding(legacy, (scene, population))?;
        let unique: std::collections::BTreeSet<_> = allowed.iter().copied().collect();
        if allowed.len() > CAPACITY || unique.len() != allowed.len() || unique.contains(&0) {
            return Err("Invalid complete native weapon skill target context".into());
        }
        if self.used() {
            for id in allowed {
                crate::enemies::builtin()?.actor(*id)?;
            }
        }
        legacy.validate(context, scene, population, allowed)?;
        if self.used() && !context.enabled() {
            return Err("Weapon skill overflow requires adopted context".into());
        }
        if self.data.rows.iter().any(|r| !unique.contains(&r.target)) {
            return Err("Weapon skill overflow names retired native target".into());
        }
        Ok(())
    }
    pub fn encode(&self, legacy: &Field) -> Result<Vec<u8>, String> {
        self.check(legacy)?;
        let mut bytes = vec![0; RECORD_SIZE];
        let Some((scene, population)) = self.data.world else {
            return Ok(bytes);
        };
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&(self.count() as u32).to_le_bytes());
        bytes[16..24].copy_from_slice(&identity().to_le_bytes());
        bytes[24..32].copy_from_slice(&scene.to_le_bytes());
        bytes[32..40].copy_from_slice(&population.to_le_bytes());
        for (r, b) in self
            .data
            .rows
            .iter()
            .zip(bytes[64..].as_chunks_mut::<8>().0.iter_mut())
        {
            b[..4].copy_from_slice(&r.target.to_le_bytes());
            b[4..6].copy_from_slice(&r.ticks.to_le_bytes());
        }
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8], legacy: &Field) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid weapon skill overflow extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            let out = Self::default();
            out.check(legacy)?;
            return Ok(out);
        }
        let count = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        if &bytes[..8] != MAGIC
            || bytes[8..12] != 1u32.to_le_bytes()
            || bytes[16..24] != identity().to_le_bytes()
            || count > EXTRA
            || bytes[40..64].iter().any(|b| *b != 0)
            || bytes[64 + count * 8..].iter().any(|b| *b != 0)
        {
            return Err("Noncanonical weapon skill overflow header/tail".into());
        }
        let mut rows = Vec::with_capacity(count);
        for b in bytes[64..64 + count * 8].as_chunks::<8>().0 {
            if b[6..] != [0; 2] {
                return Err("Weapon skill overflow reserved bytes".into());
            }
            rows.push(Entry {
                target: u32::from_le_bytes(b[..4].try_into().unwrap()),
                ticks: u16::from_le_bytes(b[4..6].try_into().unwrap()),
            });
        }
        let out = Self {
            data: Arc::new(Data {
                world: Some((
                    u64::from_le_bytes(bytes[24..32].try_into().unwrap()),
                    u64::from_le_bytes(bytes[32..40].try_into().unwrap()),
                )),
                rows,
            }),
        };
        out.check(legacy)?;
        Ok(out)
    }
}
#[cfg(test)]
mod tests;
