//! Checked128-native ENV composition. Existing eleven lanes and all seven
//! friendly actor components/ranks remain authoritative. No runtime admission.
use super::{Entry, Field, ACTORS};
use std::sync::Arc;

pub const CAPACITY: usize = 128;
pub const EXTRA: usize = CAPACITY - super::CAPACITY;
pub const RECORD_SIZE: usize = 4744;
const HEADER: usize = 64;
const ROW: usize = 40;
const MAGIC: &[u8; 8] = b"FFXIENVX";
const POLICY: &str = "enmity-overflow-v1:legacy11-authoritative:117x40:header64:128-native:seven-friendly-actors:exact-frozen-ENV-CE-VE-rank-engine:no-rng:no-epoch:existing-lane-first:no-migration:checked-union:atomic:used-empty-world-provenance-until-explicit-clear";

pub fn identity() -> u64 {
    crate::area::fingerprint(&[POLICY.as_bytes(), &super::identity().to_le_bytes()].concat())
}
pub fn validate_definition() -> Result<(), String> {
    super::validate_definition()?;
    if super::CAPACITY != 11 || ACTORS != 7 || EXTRA != 117 || HEADER + EXTRA * ROW != RECORD_SIZE {
        return Err("ENV overflow dimensions differ from its policy".into());
    }
    Ok(())
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Data {
    world: Option<(u64, u64)>,
    entries: Vec<Entry>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overflow {
    data: Arc<Data>,
}
/// Constructed only after canonical, binding, duplicate and full-bound checks.
/// Queries never add scores from duplicate lanes or reinterpret actor slots.
pub struct View<'a> {
    legacy: &'a Field,
    overflow: &'a Overflow,
}
impl View<'_> {
    fn row(&self, target: u32) -> Option<Entry> {
        self.legacy
            .entries
            .iter()
            .chain(&self.overflow.data.entries)
            .find(|e| e.target == target && target != 0)
            .copied()
    }
    pub fn len(&self) -> usize {
        self.legacy.entries.iter().filter(|e| e.target != 0).count() + self.overflow.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn targets(&self) -> impl Iterator<Item = u32> + '_ {
        self.legacy
            .entries
            .iter()
            .chain(&self.overflow.data.entries)
            .filter(|e| e.target != 0)
            .map(|e| e.target)
    }
    pub fn membership(&self, target: u32) -> u8 {
        self.row(target).map_or(0, |e| e.mask)
    }
    pub fn entry(&self, target: u32, actor: u8) -> Option<(u16, u16)> {
        let row = self.row(target)?;
        // Reuse the frozen actual row engine, including zero-score membership.
        one(row, (0, 0)).entry(target, actor)
    }
    pub fn victim(&self, target: u32, eligible: u8) -> Option<u8> {
        let row = self.row(target)?;
        one(row, (0, 0)).victim(target, eligible)
    }
}
// This is a projection of the actual Entry, not a replacement mechanic. Every
// coefficient, cap, rounding, rank update and no-effect rule runs in Field.
fn one(entry: Entry, world: (u64, u64)) -> Field {
    let mut field = Field {
        scene: world.0,
        population: world.1,
        ..Field::default()
    };
    field.entries[0] = entry;
    field
}
impl Overflow {
    pub fn used(&self) -> bool {
        self.data.world.is_some()
    }
    pub fn world(&self) -> Option<(u64, u64)> {
        self.data.world
    }
    pub fn len(&self) -> usize {
        self.data.entries.len()
    }
    /// Overflow rows only; use checked_view().is_empty() for the full union.
    pub fn is_empty(&self) -> bool {
        self.data.entries.is_empty()
    }
    fn canonical(&self) -> Result<(), String> {
        if !self.used() {
            return if self.is_empty() {
                Ok(())
            } else {
                Err("ENV overflow rows lack provenance".into())
            };
        }
        if self.world().is_some_and(|(s, p)| s == 0 || p == 0) || self.len() > EXTRA {
            return Err("Invalid ENV overflow binding or extent".into());
        }
        let mut previous = 0;
        for e in &self.data.entries {
            if !e.valid() || e.target == 0 || e.target <= previous {
                return Err("Noncanonical ENV overflow target/membership/ranks".into());
            }
            previous = e.target;
        }
        Ok(())
    }
    pub fn checked_view<'a>(&'a self, legacy: &'a Field) -> Result<View<'a>, String> {
        validate_definition()?;
        self.canonical()?;
        legacy.valid()?;
        if let Some((scene, population)) = self.world() {
            legacy.binding(scene, population)?;
        }
        let count = legacy.entries.iter().filter(|e| e.target != 0).count() + self.len();
        if count > CAPACITY
            || self
                .data
                .entries
                .iter()
                .any(|e| legacy.entries.iter().any(|l| l.target == e.target))
        {
            return Err("ENV union exceeds128 or duplicates a target across lanes".into());
        }
        Ok(View {
            legacy,
            overflow: self,
        })
    }
    fn binding(&self, legacy: &Field, scene: u64, population: u64) -> Result<(), String> {
        legacy.binding(scene, population)?;
        if self.world().is_some_and(|w| w != (scene, population)) {
            return Err("ENV overflow belongs to another world".into());
        }
        Ok(())
    }
    fn staged<T>(
        &mut self,
        legacy: &mut Field,
        operation: impl FnOnce(&mut Field, &mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        self.checked_view(legacy)?;
        let mut field = *legacy;
        let mut next = self.clone();
        let result = operation(&mut field, &mut next)?;
        next.checked_view(&field)?;
        *legacy = field;
        *self = next;
        Ok(result)
    }
    fn target<T>(
        &mut self,
        legacy: &mut Field,
        target: u32,
        world: (u64, u64),
        create: bool,
        operation: impl FnOnce(&mut Field) -> Result<T, String>,
    ) -> Result<T, String> {
        self.staged(legacy, |field, next| {
            next.binding(field, world.0, world.1)?;
            if field
                .entries
                .iter()
                .any(|e| e.target == target && target != 0)
            {
                return operation(field);
            }
            if let Some(at) = next
                .data
                .entries
                .iter()
                .position(|e| e.target == target && target != 0)
            {
                let mut row = one(next.data.entries[at], world);
                let result = operation(&mut row)?;
                let data = Arc::make_mut(&mut next.data);
                if row.is_empty() {
                    data.entries.remove(at);
                } else {
                    data.entries[at] = row.entries[0];
                }
                return Ok(result);
            }
            if !create {
                return Err("Exact ENV operation lacks its source target".into());
            }
            if field.entries.iter().any(|e| e.target == 0) {
                return operation(field);
            }
            if next.len() == EXTRA {
                return Err("Complete ENV capacity exhausted".into());
            }
            if world.0 == 0 || world.1 == 0 {
                return Err("Overflow ENV requires a nonzero native world".into());
            }
            crate::enemies::builtin()?.actor(target)?;
            let mut row = Field::default();
            let result = operation(&mut row)?;
            if row.is_empty() {
                return Ok(result);
            }
            let data = Arc::make_mut(&mut next.data);
            data.world = Some(world);
            data.entries.push(row.entries[0]);
            data.entries.sort_by_key(|e| e.target);
            Ok(result)
        })
    }
    #[allow(clippy::too_many_arguments)]
    pub fn claim(
        &mut self,
        legacy: &mut Field,
        target: u32,
        actor: u8,
        ce: u16,
        ve: u16,
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        self.target(legacy, target, (scene, population), true, |f| {
            f.claim(target, actor, ce, ve, scene, population)
        })
    }
    #[allow(clippy::too_many_arguments)]
    pub fn set_entry(
        &mut self,
        legacy: &mut Field,
        target: u32,
        actor: u8,
        ce: u16,
        ve: u16,
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        self.target(legacy, target, (scene, population), true, |f| {
            f.set_entry(target, actor, ce, ve, scene, population)
        })
    }
    pub fn damage(
        &mut self,
        legacy: &mut Field,
        target: u32,
        actor: u8,
        hp: u16,
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        if hp == 0 {
            self.checked_view(legacy)?;
            if self.used() {
                self.binding(legacy, scene, population)?;
            }
            return legacy.damage(target, actor, hp, scene, population);
        }
        self.target(legacy, target, (scene, population), true, |f| {
            f.damage(target, actor, hp, scene, population)
        })
    }
    pub fn provoke(
        &mut self,
        legacy: &mut Field,
        target: u32,
        actor: u8,
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        self.target(legacy, target, (scene, population), true, |f| {
            f.provoke(target, actor, scene, population)
        })
    }
    pub fn heal(
        &mut self,
        legacy: &mut Field,
        actor: u8,
        hp: u16,
        eligible: &[u32],
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        self.staged(legacy, |field, next| {
            next.binding(field, scene, population)?;
            field.heal(actor, hp, eligible, scene, population)?;
            if !next.is_empty() {
                for entry in &mut Arc::make_mut(&mut next.data).entries {
                    let mut row = one(*entry, (scene, population));
                    row.heal(actor, hp, eligible, scene, population)?;
                    *entry = row.entries[0];
                }
            }
            Ok(())
        })
    }
    pub fn hurt(
        &mut self,
        legacy: &mut Field,
        target: u32,
        actor: u8,
        hp: u16,
        max_hp: u16,
    ) -> Result<(), String> {
        let present = self.checked_view(legacy)?.membership(target) != 0;
        if !present {
            return Ok(());
        }
        let world = self.world().unwrap_or((legacy.scene, legacy.population));
        self.target(legacy, target, world, false, |f| {
            f.hurt(target, actor, hp, max_hp);
            Ok(())
        })
    }
    pub fn withdraw(
        &mut self,
        legacy: &mut Field,
        target: u32,
        actor: u8,
        ce: u16,
        ve: u16,
    ) -> Result<(u16, u16), String> {
        let world = self.world().unwrap_or((legacy.scene, legacy.population));
        self.target(legacy, target, world, false, |f| {
            f.withdraw(target, actor, ce, ve)
        })
    }
    pub fn transfer(
        &mut self,
        legacy: &mut Field,
        from: u8,
        percent: u8,
    ) -> Result<(u32, u32), String> {
        self.staged(legacy, |field, next| {
            let mut total = field.transfer(from, percent)?;
            let world = next.world().unwrap_or((field.scene, field.population));
            if !next.is_empty() {
                for entry in &mut Arc::make_mut(&mut next.data).entries {
                    let mut row = one(*entry, world);
                    let moved = row.transfer(from, percent)?;
                    total.0 += moved.0;
                    total.1 += moved.1;
                    *entry = row.entries[0];
                }
            }
            Ok(total)
        })
    }
    pub fn tick(&mut self, legacy: &mut Field) -> Result<(), String> {
        self.staged(legacy, |field, next| {
            field.tick();
            let world = next.world().unwrap_or((field.scene, field.population));
            if !next.is_empty() {
                for entry in &mut Arc::make_mut(&mut next.data).entries {
                    let mut row = one(*entry, world);
                    row.tick();
                    *entry = row.entries[0];
                }
            }
            Ok(())
        })
    }
    pub fn retain_targets(&mut self, legacy: &mut Field, targets: &[u32]) -> Result<(), String> {
        self.staged(legacy, |field, next| {
            field.retain_targets(targets);
            if !next.is_empty() {
                Arc::make_mut(&mut next.data)
                    .entries
                    .retain(|e| targets.contains(&e.target));
            }
            Ok(())
        })
    }
    pub fn retain_actors(&mut self, legacy: &mut Field, actors: u8) -> Result<(), String> {
        self.staged(legacy, |field, next| {
            field.retain_actors(actors);
            let world = next.world().unwrap_or((field.scene, field.population));
            if !next.is_empty() {
                let entries = &mut Arc::make_mut(&mut next.data).entries;
                for entry in entries.iter_mut() {
                    let mut row = one(*entry, world);
                    row.retain_actors(actors);
                    *entry = row.entries[0];
                }
                entries.retain(|e| e.target != 0);
            }
            Ok(())
        })
    }
    pub fn remove(&mut self, legacy: &mut Field, target: u32) -> Result<(), String> {
        let targets: Vec<_> = self
            .checked_view(legacy)?
            .targets()
            .filter(|id| *id != target)
            .collect();
        self.retain_targets(legacy, &targets)
    }
    /// Explicit local departure/clear ends provenance. Ordinary emptying via
    /// retention/decay/removal keeps the used world history intact.
    pub fn clear(&mut self, legacy: &mut Field) -> Result<(), String> {
        self.staged(legacy, |field, next| {
            field.clear();
            *next = Self::default();
            Ok(())
        })
    }
    pub fn validate(
        &self,
        legacy: &Field,
        enabled: bool,
        scene: u64,
        population: u64,
        targets: &[u32],
        actors: u8,
    ) -> Result<(), String> {
        let view = self.checked_view(legacy)?;
        if targets.len() > CAPACITY
            || targets
                .iter()
                .enumerate()
                .any(|(i, id)| *id == 0 || targets[..i].contains(id))
        {
            return Err("ENV contexts exceed128 or duplicate a native target".into());
        }
        if self.used() {
            if !enabled || self.world() != Some((scene, population)) {
                return Err("ENV overflow lacks adopted world context".into());
            }
            for id in targets {
                crate::enemies::builtin()?.actor(*id)?;
            }
        }
        legacy.validate(enabled, scene, population, targets, actors)?;
        if view
            .overflow
            .data
            .entries
            .iter()
            .any(|e| !targets.contains(&e.target) || e.mask & !actors != 0)
        {
            return Err("ENV overflow names a retired enemy or unavailable actor".into());
        }
        Ok(())
    }
    pub fn encode(&self, legacy: &Field) -> Result<Vec<u8>, String> {
        self.checked_view(legacy)?;
        let mut bytes = vec![0; RECORD_SIZE];
        let Some(world) = self.world() else {
            return Ok(bytes);
        };
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..14].copy_from_slice(&(self.len() as u16).to_le_bytes());
        bytes[14..16].copy_from_slice(&1u16.to_le_bytes());
        bytes[16..24].copy_from_slice(&identity().to_le_bytes());
        bytes[24..32].copy_from_slice(&super::identity().to_le_bytes());
        bytes[32..40].copy_from_slice(&world.0.to_le_bytes());
        bytes[40..48].copy_from_slice(&world.1.to_le_bytes());
        for (entry, row) in self
            .data
            .entries
            .iter()
            .copied()
            .zip(bytes[HEADER..].as_chunks_mut::<ROW>().0.iter_mut())
        {
            row.copy_from_slice(&one(entry, world).encode()[32..32 + ROW]);
        }
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8], legacy: &Field) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid ENV overflow extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            let result = Self::default();
            result.checked_view(legacy)?;
            return Ok(result);
        }
        let count = usize::from(u16::from_le_bytes(bytes[12..14].try_into().unwrap()));
        if &bytes[..8] != MAGIC
            || bytes[8..12] != 1u32.to_le_bytes()
            || count > EXTRA
            || bytes[14..16] != 1u16.to_le_bytes()
            || bytes[16..24] != identity().to_le_bytes()
            || bytes[24..32] != super::identity().to_le_bytes()
            || bytes[48..HEADER].iter().any(|b| *b != 0)
            || bytes[HEADER + count * ROW..].iter().any(|b| *b != 0)
        {
            return Err("Unknown or noncanonical ENV overflow header/tail".into());
        }
        let world = (
            u64::from_le_bytes(bytes[32..40].try_into().unwrap()),
            u64::from_le_bytes(bytes[40..48].try_into().unwrap()),
        );
        let mut entries = Vec::with_capacity(count);
        for row in bytes[HEADER..HEADER + count * ROW].as_chunks::<ROW>().0 {
            // Delegate exact reserved/rank/component decoding to the frozen
            // ENV codec with this actual target row and its actual binding.
            let mut actual = [0; super::RECORD_SIZE];
            actual[..4].copy_from_slice(b"ENV1");
            actual[4..8].copy_from_slice(&1u32.to_le_bytes());
            actual[8..16].copy_from_slice(&super::identity().to_le_bytes());
            actual[16..24].copy_from_slice(&world.0.to_le_bytes());
            actual[24..32].copy_from_slice(&world.1.to_le_bytes());
            actual[32..32 + ROW].copy_from_slice(row);
            entries.push(Field::decode(&actual)?.entries[0]);
        }
        let result = Self {
            data: Arc::new(Data {
                world: Some(world),
                entries,
            }),
        };
        result.checked_view(legacy)?;
        if result.encode(legacy)?.as_slice() != bytes {
            return Err("Noncanonical ENV overflow bytes".into());
        }
        Ok(result)
    }
}
#[cfg(test)]
mod tests;
