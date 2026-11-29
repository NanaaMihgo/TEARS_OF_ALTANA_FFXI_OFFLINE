//! Checked native overflow for the frozen BFX1 field. This is a standalone
//! domain record, not a capability, save-envelope revision or buff producer.
//! A used-empty record retains its original world binding. Actual owner/HP,
//! access and historical source provenance remain outer-context obligations.
use super::*;
use std::{collections::BTreeSet, sync::Arc};

pub const RECORD_SIZE: usize = 99280;
pub const CAPACITY: usize = 117;
pub const NATIVE_CAPACITY: usize = 128;
const MAGIC: &[u8; 8] = b"FFXIBXO1";
const HEADER: usize = 64;
const PAIR_SIZE: usize = SLOT_SIZE + ROW_SIZE;

pub fn identity() -> u64 {
    let mut bytes = b"BFX-overflow-v1:64+117x848:buff272-harmful576:dense-native-actor-order:world-history:legacy-lanes:single-legacy-epoch-draw:atomic-cow".to_vec();
    bytes.extend_from_slice(&super::identity().to_le_bytes());
    crate::area::fingerprint(&bytes)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pair {
    buffs: Slots,
    harmful: Harmful,
}
impl Pair {
    fn key(self) -> Option<Key> {
        self.harmful.key
    }
    fn actor(self) -> Option<u32> {
        match self.key()?.target {
            Target::Enemy(id) => Some(id),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Data {
    scene: u64,
    population: u64,
    pairs: Vec<Pair>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overflow {
    data: Arc<Data>,
}
impl Overflow {
    pub fn used(&self) -> bool {
        *self.data != Data::default()
    }
    pub fn len(&self) -> usize {
        self.data.pairs.len()
    }
    pub fn is_empty(&self) -> bool {
        self.data.pairs.is_empty()
    }
    pub fn world(&self) -> Option<(u64, u64)> {
        self.used()
            .then_some((self.data.scene, self.data.population))
    }
    fn index(&self, key: Key) -> Option<usize> {
        self.data.pairs.iter().position(|p| p.key() == Some(key))
    }
    /// Exact fixed extent allocated on the heap; no legacy tail is repurposed.
    pub fn encode(&self, legacy: &Field) -> Result<Vec<u8>, String> {
        legacy.expanded(self).validate()?;
        let mut b = vec![0; RECORD_SIZE];
        if !self.used() {
            return Ok(b);
        }
        b[..8].copy_from_slice(MAGIC);
        put16(&mut b, 8, 1);
        put16(&mut b, 10, self.len() as u16);
        put64(&mut b, 16, identity());
        put64(&mut b, 24, self.data.scene);
        put64(&mut b, 32, self.data.population);
        for (i, pair) in self.data.pairs.iter().enumerate() {
            let row = &mut b[HEADER + i * PAIR_SIZE..][..PAIR_SIZE];
            encode_slots(&mut row[..SLOT_SIZE], pair.buffs)?;
            encode_harmful(&mut row[SLOT_SIZE..], pair.harmful)?;
        }
        Ok(b)
    }
    pub fn decode(b: &[u8], legacy: &Field) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Wrong Bard native overflow extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            let out = Self::default();
            legacy.expanded(&out).validate()?;
            return Ok(out);
        }
        if &b[..8] != MAGIC
            || get16(b, 8) != 1
            || get64(b, 16) != identity()
            || usize::from(get16(b, 10)) > CAPACITY
        {
            return Err("Unknown Bard native overflow revision/identity/count".into());
        }
        let mut data = Data {
            scene: get64(b, 24),
            population: get64(b, 32),
            pairs: Vec::new(),
        };
        for i in 0..usize::from(get16(b, 10)) {
            let row = &b[HEADER + i * PAIR_SIZE..][..PAIR_SIZE];
            data.pairs.push(Pair {
                buffs: decode_slots(&row[..SLOT_SIZE])?,
                harmful: decode_harmful(&row[SLOT_SIZE..])?,
            });
        }
        let out = Self {
            data: Arc::new(data),
        };
        if out.encode(legacy)?.as_slice() != b {
            return Err("Noncanonical Bard native overflow padding/rows".into());
        }
        Ok(out)
    }
}

pub struct View<'a> {
    legacy: &'a Field,
    overflow: &'a Overflow,
}
pub struct ViewMut<'a> {
    legacy: &'a mut Field,
    overflow: &'a mut Overflow,
}
impl Field {
    pub fn expanded<'a>(&'a self, overflow: &'a Overflow) -> View<'a> {
        View {
            legacy: self,
            overflow,
        }
    }
    pub fn expanded_mut<'a>(&'a mut self, overflow: &'a mut Overflow) -> ViewMut<'a> {
        ViewMut {
            legacy: self,
            overflow,
        }
    }
}
impl View<'_> {
    pub fn adopted(&self) -> bool {
        self.legacy.adopted()
    }
    pub fn used(&self) -> bool {
        self.legacy.used() || self.overflow.used()
    }
    pub fn counters(&self) -> (u64, u64) {
        self.legacy.counters()
    }
    pub fn character(&self) -> Character {
        self.legacy.character()
    }
    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.legacy
            .keys()
            .chain(self.overflow.data.pairs.iter().filter_map(|p| p.key()))
    }
    pub fn beneficial_songs(&self) -> impl Iterator<Item = (BuffTarget, SongId)> + '_ {
        self.legacy
            .beneficial_songs()
            .chain(self.overflow.data.pairs.iter().flat_map(|p| {
                p.buffs
                    .effects
                    .iter()
                    .flatten()
                    .filter_map(move |e| p.key().map(|k| (BuffTarget::Enemy(k), e.quote.song)))
            }))
    }
    pub fn harmful_effects(&self) -> impl Iterator<Item = (Key, SongId, Origin)> + '_ {
        self.legacy
            .harmful_effects()
            .chain(self.overflow.data.pairs.iter().flat_map(|p| {
                p.harmful
                    .effects
                    .iter()
                    .flatten()
                    .filter_map(move |e| p.key().map(|k| (k, e.quote.song, e.origin)))
            }))
    }
    pub fn harmful_songs(&self) -> impl Iterator<Item = (Key, SongId)> + '_ {
        self.harmful_effects().map(|(k, s, _)| (k, s))
    }
    fn row(&self, key: Key) -> Option<Harmful> {
        self.legacy
            .key_index(key)
            .map(|i| self.legacy.harmful[i])
            .or_else(|| {
                self.overflow
                    .index(key)
                    .map(|i| self.overflow.data.pairs[i].harmful)
            })
    }
    fn slots(&self, target: BuffTarget) -> Option<Slots> {
        self.legacy.slots(target).copied().or_else(|| match target {
            BuffTarget::Enemy(k) => self
                .overflow
                .index(k)
                .map(|i| self.overflow.data.pairs[i].buffs),
            _ => None,
        })
    }
    pub fn modifiers(&self, r: Recipient) -> Modifiers {
        self.legacy.modifiers(r)
    }
    pub fn enemy_modifiers(&self, key: Key) -> Modifiers {
        self.slots(BuffTarget::Enemy(key))
            .map_or_else(Modifiers::default, project)
    }
    pub fn slow(&self, key: Key) -> u16 {
        self.row(key)
            .and_then(|r| r.effects[2])
            .map_or(0, |e| e.power)
    }
    pub fn sleep(&self, key: Key) -> u32 {
        self.row(key)
            .and_then(|r| r.effects[1])
            .map_or(0, |e| e.remaining)
    }
    pub fn element_down(&self, key: Key, element: Element) -> u16 {
        self.row(key)
            .and_then(|r| r.effects[3])
            .filter(|e| catalog::definition(e.quote.song).affected_element == Some(element))
            .map_or(0, |e| e.power)
    }
    pub fn recovery(&self, r: Recipient) -> Option<Recovery> {
        self.legacy.recovery(r)
    }
    pub fn hostile_release_fresh(&self, key: Key, origin: Origin) -> Result<bool, String> {
        self.legacy.require_adopted()?;
        key.validate()?;
        origin.validate()?;
        let row = self.row(key).ok_or("Missing Bard harmful recipient life")?;
        Ok(origin.serial > row.marks[channel(origin)])
    }
    /// This validates represented field data, not actual HP, access or ownership.
    /// Outer context must authenticate every key against its actual current life.
    pub fn validate(&self) -> Result<(), String> {
        self.legacy.validate()?;
        if !self.overflow.used() {
            return Ok(());
        }
        self.legacy.require_adopted()?;
        let data = &self.overflow.data;
        if data.scene == 0 || data.population == 0 || data.pairs.len() > CAPACITY {
            return Err("Bard native overflow lacks bounded world context".into());
        }
        let world = (data.scene, data.population);
        for key in self.legacy.harmful[..11].iter().filter_map(|r| r.key) {
            if (key.scene, key.population) != world {
                return Err("Legacy Bard native life differs from overflow world".into());
            }
        }
        let mut targets: BTreeSet<_> = self
            .legacy
            .keys()
            .filter_map(|k| match k.target {
                Target::Enemy(id) => Some(id),
                _ => None,
            })
            .collect();
        // Character arrival copies categories11..18 from another world's
        // allocator and takes maximum counters. Their same-number epochs are
        // valid distinct typed lives. Only this world's native/hostile-PET
        // allocation lanes must remain distinct from overflow native epochs.
        let mut epochs: BTreeSet<_> = self
            .legacy
            .harmful
            .iter()
            .enumerate()
            .filter_map(|(i, row)| {
                row.key
                    .filter(|key| i < 11 || i == 19 && (key.scene, key.population) == world)
            })
            .map(|key| key.epoch)
            .collect();
        let mut previous = 0;
        for pair in &data.pairs {
            let key = pair
                .key()
                .ok_or("Bard native overflow row lacks its life")?;
            key.validate()?;
            let actor = pair.actor().ok_or("Non-native Bard overflow category")?;
            if actor <= previous
                || key.epoch > self.legacy.epoch
                || (key.scene, key.population) != world
                || !targets.insert(actor)
                || !epochs.insert(key.epoch)
            {
                return Err(
                    "Unsorted, duplicate, stale-counter or wrong-world Bard overflow life".into(),
                );
            }
            previous = actor;
            validate_pair(*pair)?;
        }
        if self
            .keys()
            .filter(|k| matches!(k.target, Target::Enemy(_)))
            .count()
            > NATIVE_CAPACITY
        {
            return Err("Bard native life capacity exhausted".into());
        }
        Ok(())
    }
    pub fn validate_world(&self, world: (u64, u64)) -> Result<(), String> {
        self.validate()?;
        if self.overflow.world().is_some_and(|w| w != world)
            || self
                .keys()
                .any(|k| matches!(k.target, Target::Enemy(_)) && (k.scene, k.population) != world)
        {
            return Err("Bard native field differs from actual world".into());
        }
        Ok(())
    }
}
impl ViewMut<'_> {
    pub fn view(&self) -> View<'_> {
        View {
            legacy: self.legacy,
            overflow: self.overflow,
        }
    }
    fn transaction<T>(
        &mut self,
        operation: impl FnOnce(&mut Field, &mut Overflow) -> Result<T, String>,
    ) -> Result<T, String> {
        self.view().validate()?;
        let mut legacy = *self.legacy;
        let mut overflow = self.overflow.clone();
        let out = operation(&mut legacy, &mut overflow)?;
        legacy.expanded(&overflow).validate()?;
        *self.legacy = legacy;
        *self.overflow = overflow;
        Ok(out)
    }
    pub fn ensure_key(&mut self, target: Target, world: (u64, u64)) -> Result<Key, String> {
        self.transaction(|legacy, overflow| {
            legacy.require_adopted()?;
            if let Some(key) = legacy
                .expanded(overflow)
                .keys()
                .find(|k| k.target == target)
            {
                let bound = matches!(
                    target,
                    Target::Enemy(_) | Target::Friendly(Recipient::HostilePet { .. })
                );
                let expected = if bound { world } else { (0, 0) };
                return if (key.scene, key.population) == expected {
                    Ok(key)
                } else {
                    Err("Retire Bard recipient before world replacement".into())
                };
            }
            if !matches!(target, Target::Enemy(_))
                || legacy.harmful[..11].iter().any(|r| r.key.is_none())
            {
                return legacy.ensure_key(target, world);
            }
            if overflow.len() >= CAPACITY {
                return Err("Bard native recipient capacity exhausted".into());
            }
            if world.0 == 0 || world.1 == 0 || overflow.world().is_some_and(|w| w != world) {
                return Err("Bard overflow allocation has wrong world".into());
            }
            let epoch = legacy
                .epoch
                .checked_add(1)
                .ok_or("Bard life counter exhausted")?;
            let key = Key {
                target,
                scene: world.0,
                population: world.1,
                epoch,
            };
            key.validate()?;
            let data = Arc::make_mut(&mut overflow.data);
            data.scene = world.0;
            data.population = world.1;
            data.pairs.push(Pair {
                harmful: Harmful {
                    key: Some(key),
                    ..Harmful::default()
                },
                ..Pair::default()
            });
            data.pairs.sort_by_key(|p| p.actor().unwrap_or(0));
            legacy.epoch = epoch;
            Ok(key)
        })
    }
    pub fn apply_beneficial(
        &mut self,
        target: BuffTarget,
        origin: Origin,
        quote: Quote,
    ) -> Result<bool, String> {
        self.transaction(|legacy, overflow| {
            legacy.require_adopted()?;
            validate_beneficial(target, origin, quote)?;
            if legacy.slots(target).is_some() {
                return legacy.apply_beneficial(target, origin, quote);
            }
            let BuffTarget::Enemy(key) = target else {
                return Err("Missing Bard buff recipient life".into());
            };
            let i = overflow
                .index(key)
                .ok_or("Missing Bard buff recipient life")?;
            apply_slots(
                &mut Arc::make_mut(&mut overflow.data).pairs[i].buffs,
                origin,
                quote,
            )
        })
    }
    pub fn apply_hostile(
        &mut self,
        key: Key,
        origin: Origin,
        quote: Quote,
        divisor: u8,
    ) -> Result<bool, String> {
        self.transaction(|legacy, overflow| {
            legacy.require_adopted()?;
            let slot = validate_hostile(key, origin, quote, divisor)?;
            if legacy.key_index(key).is_some() {
                return legacy.apply_hostile(key, origin, quote, divisor);
            }
            let i = overflow
                .index(key)
                .ok_or("Missing Bard harmful recipient life")?;
            apply_row(
                &mut Arc::make_mut(&mut overflow.data).pairs[i].harmful,
                origin,
                quote,
                divisor,
                slot,
            )
        })
    }
    pub fn consume_hostile_release(&mut self, key: Key, origin: Origin) -> Result<bool, String> {
        self.transaction(|legacy, overflow| {
            if !legacy
                .expanded(overflow)
                .hostile_release_fresh(key, origin)?
            {
                return Ok(false);
            }
            row_mut(legacy, overflow, key)?.marks[channel(origin)] = origin.serial;
            Ok(true)
        })
    }
    pub fn move_debuffs(&mut self, old: Key, new: Key) -> Result<(), String> {
        self.transaction(|legacy, overflow| {
            legacy.require_adopted()?;
            let src = legacy
                .expanded(overflow)
                .row(old)
                .ok_or("Missing Bard transfer source")?;
            let dst = legacy
                .expanded(overflow)
                .row(new)
                .ok_or("Missing Bard transfer destination")?;
            if old == new {
                return Ok(());
            }
            if dst.effects.iter().any(Option::is_some) {
                return Err("Bard transfer destination has retained effects".into());
            }
            let dst = row_mut(legacy, overflow, new)?;
            for (mark, source) in dst.marks.iter_mut().zip(src.marks) {
                *mark = (*mark).max(source);
            }
            dst.effects = src.effects;
            row_mut(legacy, overflow, old)?.effects = [None; 4];
            Ok(())
        })
    }
    pub fn wake(&mut self, key: Key) -> Result<bool, String> {
        self.transaction(|legacy, overflow| {
            key.validate()?;
            let Some(row) = legacy.expanded(overflow).row(key) else {
                return Ok(false);
            };
            if row.effects[1].is_none() {
                return Ok(false);
            }
            row_mut(legacy, overflow, key)?.effects[1] = None;
            Ok(true)
        })
    }
    pub fn dispel_one(&mut self, target: BuffTarget) -> Result<bool, String> {
        self.transaction(|legacy, overflow| {
            if legacy.slots(target).is_some() {
                return Ok(legacy.dispel_one(target));
            }
            let BuffTarget::Enemy(key) = target else {
                return Ok(false);
            };
            let Some(i) = overflow.index(key) else {
                return Ok(false);
            };
            let slots = &mut Arc::make_mut(&mut overflow.data).pairs[i].buffs;
            let index = slots
                .effects
                .iter()
                .enumerate()
                .filter_map(|(i, e)| e.map(|e| (i, e.remaining)))
                .min_by_key(|(i, t)| (*t, *i))
                .map(|(i, _)| i);
            if let Some(i) = index {
                slots.effects[i] = None;
                Ok(true)
            } else {
                Ok(false)
            }
        })
    }
    pub fn retire(&mut self, key: Key) -> Result<bool, String> {
        self.transaction(|legacy, overflow| {
            if legacy.key_index(key).is_some() {
                legacy.retire(key);
                return Ok(true);
            }
            if let Some(i) = overflow.index(key) {
                Arc::make_mut(&mut overflow.data).pairs.remove(i);
                return Ok(true);
            }
            Ok(false)
        })
    }
    pub fn tick(&mut self, eligible: [bool; 7]) -> Result<Vec<Pulse>, String> {
        self.transaction(|legacy, overflow| {
            let mut out = legacy.tick(eligible)?;
            if !overflow.is_empty() {
                for pair in &mut Arc::make_mut(&mut overflow.data).pairs {
                    advance_native(&mut pair.buffs, pair.harmful.key, &mut out)?;
                    advance_harmful(&mut pair.harmful, eligible, &mut out)?;
                }
            }
            Ok(out)
        })
    }
    pub fn sample_percent(&mut self, chance: u8) -> Result<bool, String> {
        self.transaction(|l, _| l.sample_percent(chance))
    }
    pub fn sample_percentile(&mut self) -> Result<u8, String> {
        self.transaction(|l, _| l.sample_percentile())
    }
    pub fn on_friendly_ko(&mut self, r: Recipient) -> Result<(), String> {
        self.transaction(|l, _| {
            l.on_friendly_ko(r);
            Ok(())
        })
    }
    pub fn clear_friendly(&mut self, r: Recipient) -> Result<(), String> {
        self.transaction(|l, _| {
            l.clear_friendly(r);
            Ok(())
        })
    }
    pub fn take_recovery(&mut self, r: Recipient) -> Result<Option<Recovery>, String> {
        self.transaction(|l, _| Ok(l.take_recovery(r)))
    }
}
fn row_mut<'a>(
    legacy: &'a mut Field,
    overflow: &'a mut Overflow,
    key: Key,
) -> Result<&'a mut Harmful, String> {
    if let Some(i) = legacy.key_index(key) {
        return Ok(&mut legacy.harmful[i]);
    }
    let i = overflow
        .index(key)
        .ok_or("Missing Bard harmful recipient life")?;
    Ok(&mut Arc::make_mut(&mut overflow.data).pairs[i].harmful)
}
fn validate_pair(pair: Pair) -> Result<(), String> {
    for (slot, e) in pair.harmful.effects.iter().enumerate() {
        if let Some(e) = e {
            e.validate(true)?;
            if harm_slot(catalog::definition(e.quote.song).family) != Some(slot)
                || e.origin.serial > pair.harmful.marks[channel(e.origin)]
            {
                return Err("Bard overflow harmful receipt mismatch".into());
            }
        }
    }
    for e in pair.buffs.effects.iter().flatten() {
        e.validate(false)?;
        if !matches!(e.origin.source, Source::Enemy(_))
            || e.origin.serial > pair.buffs.marks[channel(e.origin)]
            || catalog::definition(e.quote.song).family == Family::Hymnus
        {
            return Err("Bard overflow beneficial receipt side mismatch".into());
        }
    }
    if let [Some(a), Some(b)] = pair.buffs.effects {
        if a.quote.song == b.quote.song
            || (catalog::definition(a.quote.song).family == Family::Mazurka
                && catalog::definition(b.quote.song).family == Family::Mazurka)
        {
            return Err("Duplicate/exclusive Bard overflow buffs".into());
        }
    }
    Ok(())
}
fn encode_harmful(b: &mut [u8], row: Harmful) -> Result<(), String> {
    if let Some(key) = row.key {
        b[..48].copy_from_slice(&key.encode()?);
    }
    put64(b, 48, row.marks[0]);
    put64(b, 56, row.marks[1]);
    for (i, e) in row.effects.iter().enumerate() {
        encode_effect(&mut b[64 + i * EFFECT_SIZE..][..EFFECT_SIZE], *e)?;
    }
    Ok(())
}
fn decode_harmful(b: &[u8]) -> Result<Harmful, String> {
    let key = if b[..48].iter().all(|n| *n == 0) {
        None
    } else {
        Some(Key::decode(&b[..48])?)
    };
    let mut row = Harmful {
        key,
        marks: [get64(b, 48), get64(b, 56)],
        ..Harmful::default()
    };
    for (i, e) in row.effects.iter_mut().enumerate() {
        *e = decode_effect(&b[64 + i * EFFECT_SIZE..][..EFFECT_SIZE])?;
    }
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bard_music::{Aim, Capture},
        bard_runtime::Runtime,
    };
    const WORLD: (u64, u64) = (3, 7);
    fn capture() -> Capture {
        Capture {
            main_bard: true,
            level: 75,
            singing: 225,
            instrument_skill: 225,
            instrument: Some(17345),
            charisma: 80,
            ranks: [0; 9],
            magic_haste: 0,
            soul_voice: false,
            nightingale: false,
            troubadour: false,
            pianissimo: false,
        }
    }
    fn q(id: u16) -> Quote {
        music::quote(SongId::new(id).unwrap(), capture()).unwrap()
    }
    fn origin(serial: u64) -> Origin {
        Origin {
            source: Source::Player,
            serial,
        }
    }
    fn enemy(key: Key, serial: u64) -> Origin {
        Origin {
            source: Source::Enemy(key),
            serial,
        }
    }
    fn fields() -> (Field, Overflow) {
        let mut legacy = Field::default();
        legacy.adopt();
        (legacy, Overflow::default())
    }
    fn keys(legacy: &mut Field, overflow: &mut Overflow, count: u32) -> Vec<Key> {
        (1..=count)
            .map(|id| {
                legacy
                    .expanded_mut(overflow)
                    .ensure_key(Target::Enemy(id), WORLD)
                    .unwrap()
            })
            .collect()
    }
    /// Standalone authentic BRU payment/release: no HP, learned-source or job
    /// admission claim. The legacy paid recast is retained through cold decode.
    fn paid(runtime: &mut Runtime, key: Key, id: u16) -> crate::bard_runtime::Pending {
        let quote = q(id);
        assert!(runtime
            .begin(Source::Player, WORLD, quote, Aim::Hostile(key))
            .unwrap());
        assert_eq!(
            runtime.song_recast(Source::Player, quote.song),
            quote.recast
        );
        for _ in 0..quote.casting / 2 {
            runtime.tick();
        }
        *runtime = Runtime::decode(&runtime.encode()).unwrap();
        while runtime.pending(Source::Player).unwrap().remaining > 0 {
            runtime.tick();
        }
        let result = runtime.take_ready(Source::Player).unwrap().unwrap();
        assert_eq!(
            runtime.song_recast(Source::Player, quote.song),
            quote.recast.saturating_sub(quote.casting)
        );
        result
    }
    #[test]
    fn bard_expanded_unused_has_exact_legacy_bytes_tick_output_and_draws() {
        let (mut old, mut overflow) = fields();
        let key = old.ensure_key(Target::Enemy(22), WORLD).unwrap();
        old.apply_hostile(key, origin(1), q(368), 1).unwrap();
        old.apply_beneficial(BuffTarget::Friendly(Recipient::Player), origin(2), q(378))
            .unwrap();
        let mut expanded = old;
        for _ in 0..181 {
            assert_eq!(
                old.tick([true; 7]).unwrap(),
                expanded
                    .expanded_mut(&mut overflow)
                    .tick([true; 7])
                    .unwrap()
            );
            assert_eq!(old.encode().unwrap(), expanded.encode().unwrap());
        }
        for chance in [0, 1, 50, 100] {
            assert_eq!(
                old.sample_percent(chance).unwrap(),
                expanded
                    .expanded_mut(&mut overflow)
                    .sample_percent(chance)
                    .unwrap()
            );
        }
        assert_eq!(old.encode().unwrap(), expanded.encode().unwrap());
        assert!(!overflow.used());
        assert!(overflow.encode(&expanded).unwrap().iter().all(|v| *v == 0));
    }
    #[test]
    fn bard_expanded_128_actual_keys_fixed_friendly_pet_categories_lane_holes_and_cow() {
        let (mut legacy, mut overflow) = fields();
        let native = keys(&mut legacy, &mut overflow, 128);
        assert_eq!(overflow.len(), 117);
        assert_eq!(legacy.expanded(&overflow).keys().count(), 128);
        let friendly = legacy
            .expanded_mut(&mut overflow)
            .ensure_key(Target::Friendly(Recipient::Player), WORLD)
            .unwrap();
        let player_pet = legacy
            .expanded_mut(&mut overflow)
            .ensure_key(
                Target::Friendly(Recipient::PlayerPet { generation: 7 }),
                WORLD,
            )
            .unwrap();
        let hostile_pet = legacy
            .expanded_mut(&mut overflow)
            .ensure_key(
                Target::Friendly(Recipient::HostilePet {
                    owner: 900,
                    generation: 8,
                }),
                WORLD,
            )
            .unwrap();
        assert_eq!(
            (
                legacy.key_index(friendly),
                legacy.key_index(player_pet),
                legacy.key_index(hostile_pet)
            ),
            (Some(11), Some(18), Some(19))
        );
        let bytes = (legacy.encode().unwrap(), overflow.encode(&legacy).unwrap());
        let counters = legacy.counters();
        assert!(legacy
            .expanded_mut(&mut overflow)
            .ensure_key(Target::Enemy(999), WORLD)
            .is_err());
        assert_eq!(
            (legacy.encode().unwrap(), overflow.encode(&legacy).unwrap()),
            bytes
        );
        assert_eq!(legacy.counters(), counters);
        let original = overflow.clone();
        let original_legacy = legacy;
        assert!(Arc::ptr_eq(&overflow.data, &original.data));
        assert!(legacy
            .expanded_mut(&mut overflow)
            .retire(native[0])
            .unwrap());
        assert_eq!(
            legacy
                .expanded_mut(&mut overflow)
                .ensure_key(native[11].target, WORLD)
                .unwrap(),
            native[11]
        );
        assert_eq!(
            overflow.encode(&legacy).unwrap(),
            original.encode(&original_legacy).unwrap()
        );
        let replacement = legacy
            .expanded_mut(&mut overflow)
            .ensure_key(Target::Enemy(999), WORLD)
            .unwrap();
        assert_eq!(legacy.key_index(replacement), Some(0));
        assert!(legacy
            .expanded_mut(&mut overflow)
            .retire(native[11])
            .unwrap());
        assert!(!Arc::ptr_eq(&overflow.data, &original.data));
        assert_eq!(original.len(), 117);
        assert_eq!(overflow.len(), 116);
        assert_eq!(original_legacy.expanded(&original).keys().count(), 131);
        assert_eq!(original.encode(&original_legacy).unwrap(), bytes.1);
    }
    #[test]
    fn bard_expanded_strict_codec_world_alias_padding_and_counter_refusal() {
        let (mut legacy, mut overflow) = fields();
        let native = keys(&mut legacy, &mut overflow, 12);
        assert!(legacy
            .expanded_mut(&mut overflow)
            .apply_hostile(native[11], origin(1), q(368), 2)
            .unwrap());
        for _ in 0..17 {
            legacy.expanded_mut(&mut overflow).tick([true; 7]).unwrap();
        }
        let bytes = overflow.encode(&legacy).unwrap();
        assert_eq!(bytes.len(), RECORD_SIZE);
        assert_eq!(Overflow::decode(&bytes, &legacy).unwrap(), overflow);
        for offset in [
            12,
            40,
            HEADER + SLOT_SIZE + 64 + 115,
            HEADER + PAIR_SIZE,
            RECORD_SIZE - 1,
        ] {
            let mut invalid = bytes.clone();
            invalid[offset] ^= 1;
            assert!(
                Overflow::decode(&invalid, &legacy).is_err(),
                "offset{offset}"
            );
        }
        assert!(Overflow::decode(&bytes[..bytes.len() - 1], &legacy).is_err());
        assert!(legacy.expanded(&overflow).validate_world((3, 8)).is_err());
        let mut invalid = overflow.clone();
        Arc::make_mut(&mut invalid.data).pairs[0].harmful.key = Some(native[0]);
        assert!(legacy.expanded(&invalid).validate().is_err());
        let mut rollback = legacy;
        rollback.epoch = native[11].epoch - 1;
        assert!(rollback.expanded(&overflow).validate().is_err());
        let original = (legacy, overflow.clone());
        assert!(legacy
            .expanded_mut(&mut overflow)
            .ensure_key(Target::Enemy(14), (4, 8))
            .is_err());
        assert_eq!((legacy, overflow.clone()), original);
        legacy.epoch = u64::MAX;
        let before = (legacy, overflow.clone());
        assert!(legacy
            .expanded_mut(&mut overflow)
            .ensure_key(Target::Enemy(14), WORLD)
            .is_err());
        assert_eq!((legacy, overflow.clone()), before);
        legacy.draws = u64::MAX;
        let before = (legacy, overflow.clone());
        assert!(legacy
            .expanded_mut(&mut overflow)
            .sample_percentile()
            .is_err());
        assert!(!legacy
            .expanded_mut(&mut overflow)
            .sample_percent(0)
            .unwrap());
        assert_eq!((legacy, overflow), before);
    }
    #[test]
    fn bard_expanded_paid_requiem_foe_elegy_threnody_cold_phases_wake_and_replay() {
        let (mut legacy, mut overflow) = fields();
        let key = keys(&mut legacy, &mut overflow, 12)[11];
        let mut runtime = Runtime::default();
        runtime.adopt();
        for id in [368, 463, 421, 454] {
            let release = paid(&mut runtime, key, id);
            assert!(legacy
                .expanded_mut(&mut overflow)
                .apply_hostile(key, release.origin, release.quote, 1)
                .unwrap());
            assert!(!legacy
                .expanded_mut(&mut overflow)
                .apply_hostile(key, release.origin, release.quote, 1)
                .unwrap());
        }
        let (epoch, draws) = legacy.counters();
        let cold_legacy = Field::decode(&legacy.encode().unwrap()).unwrap();
        let mut cold = Overflow::decode(&overflow.encode(&legacy).unwrap(), &cold_legacy).unwrap();
        let mut cold_legacy = cold_legacy;
        assert_eq!(legacy.expanded(&overflow).harmful_songs().count(), 4);
        assert!(legacy.expanded(&overflow).sleep(key) > 0);
        assert!(legacy.expanded(&overflow).slow(key) > 0);
        let affected = catalog::definition(SongId::new(454).unwrap())
            .affected_element
            .unwrap();
        assert_eq!(
            legacy.expanded(&overflow).element_down(key, affected),
            q(454).power
        );
        for tick in 1..=180 {
            let a = legacy.expanded_mut(&mut overflow).tick([true; 7]).unwrap();
            let b = cold_legacy.expanded_mut(&mut cold).tick([true; 7]).unwrap();
            assert_eq!(a, b);
            assert_eq!((legacy, overflow.clone()), (cold_legacy, cold.clone()));
            if tick == 180 {
                assert!(
                    matches!(a.as_slice(),[Pulse::Damage {key:k,amount, ..}] if *k==key && *amount==q(368).power)
                );
            } else {
                assert!(a.is_empty());
            }
        }
        assert_eq!(legacy.counters(), (epoch, draws));
        assert!(legacy.expanded_mut(&mut overflow).wake(key).unwrap());
        assert_eq!(legacy.expanded(&overflow).sleep(key), 0);
        assert!(!legacy
            .expanded_mut(&mut overflow)
            .apply_hostile(key, origin(2), q(463), 1)
            .unwrap());
        assert!(legacy
            .expanded_mut(&mut overflow)
            .apply_hostile(key, origin(5), q(463), 1)
            .unwrap());
        assert!(
            !legacy
                .expanded_mut(&mut overflow)
                .apply_hostile(key, origin(6), q(463), 1)
                .unwrap(),
            "active Lullaby never refreshes"
        );
    }
    #[test]
    fn bard_expanded_cross_lane_transfer_keeps_all_payload_phases_and_max_marks() {
        let (mut legacy, mut overflow) = fields();
        let key = keys(&mut legacy, &mut overflow, 12)[11];
        let pet = legacy
            .expanded_mut(&mut overflow)
            .ensure_key(
                Target::Friendly(Recipient::PlayerPet { generation: 9 }),
                WORLD,
            )
            .unwrap();
        for (n, id) in [368, 463, 421, 454].into_iter().enumerate() {
            legacy
                .expanded_mut(&mut overflow)
                .apply_hostile(key, origin(n as u64 + 1), q(id), 1)
                .unwrap();
        }
        for _ in 0..17 {
            legacy.expanded_mut(&mut overflow).tick([true; 7]).unwrap();
        }
        legacy
            .expanded_mut(&mut overflow)
            .consume_hostile_release(pet, origin(100))
            .unwrap();
        let row = legacy.expanded(&overflow).row(key).unwrap();
        legacy
            .expanded_mut(&mut overflow)
            .move_debuffs(key, pet)
            .unwrap();
        let moved = legacy.expanded(&overflow).row(pet).unwrap();
        assert_eq!(moved.effects, row.effects);
        assert_eq!(moved.marks, [100, 0]);
        assert_eq!(
            legacy.expanded(&overflow).row(key).unwrap().effects,
            [None; 4]
        );
        let bytes = overflow.encode(&legacy).unwrap();
        assert_eq!(Overflow::decode(&bytes, &legacy).unwrap(), overflow);
        assert!(!legacy
            .expanded(&overflow)
            .hostile_release_fresh(pet, origin(99))
            .unwrap());
        legacy
            .expanded_mut(&mut overflow)
            .move_debuffs(pet, key)
            .unwrap();
        assert_eq!(
            legacy.expanded(&overflow).row(key).unwrap().effects,
            row.effects
        );
        assert_eq!(legacy.expanded(&overflow).row(key).unwrap().marks, [100, 0]);
        legacy
            .expanded_mut(&mut overflow)
            .apply_hostile(pet, origin(101), q(368), 1)
            .unwrap();
        let before = (legacy, overflow.clone());
        assert!(legacy
            .expanded_mut(&mut overflow)
            .move_debuffs(key, pet)
            .is_err());
        assert_eq!((legacy, overflow.clone()), before);
        legacy.expanded_mut(&mut overflow).retire(key).unwrap();
        let successor = legacy
            .expanded_mut(&mut overflow)
            .ensure_key(key.target, WORLD)
            .unwrap();
        assert!(successor.epoch > key.epoch);
        assert_eq!(legacy.expanded(&overflow).sleep(successor), 0);
        assert!(!legacy.expanded_mut(&mut overflow).wake(key).unwrap());
    }
    #[test]
    fn bard_expanded_native_buffs_decay_pulse_finale_voice_and_used_empty_history() {
        let (mut legacy, mut overflow) = fields();
        let native = keys(&mut legacy, &mut overflow, 12);
        let key = native[11];
        let before = overflow.clone();
        assert!(legacy
            .expanded_mut(&mut overflow)
            .apply_beneficial(BuffTarget::Enemy(key), enemy(native[0], 1), q(431))
            .unwrap());
        assert_eq!(
            before.data.pairs[0].buffs,
            Slots::default(),
            "COW isolates the previous candidate"
        );
        for _ in 0..600 {
            legacy.expanded_mut(&mut overflow).tick([true; 7]).unwrap();
        }
        let etude = legacy
            .expanded(&overflow)
            .slots(BuffTarget::Enemy(key))
            .unwrap()
            .effects
            .into_iter()
            .flatten()
            .next()
            .unwrap();
        assert_eq!(etude.power, q(431).power - q(431).min_power);
        assert!(legacy
            .expanded_mut(&mut overflow)
            .apply_beneficial(BuffTarget::Enemy(key), enemy(native[0], 2), q(378))
            .unwrap());
        for tick in 1..=180 {
            let pulses = legacy.expanded_mut(&mut overflow).tick([true; 7]).unwrap();
            if tick == 180 {
                assert!(
                    matches!(pulses.as_slice(),[Pulse::EnemyHeal {key:k,hp,..}] if *k==key && *hp==q(378).power)
                );
            } else {
                assert!(pulses.is_empty());
            }
        }
        let count = legacy.expanded(&overflow).beneficial_songs().count();
        assert_eq!(count, 2);
        assert!(legacy
            .expanded_mut(&mut overflow)
            .dispel_one(BuffTarget::Enemy(key))
            .unwrap());
        assert_eq!(legacy.expanded(&overflow).beneficial_songs().count(), 1);
        let mut voice = capture();
        voice.instrument = None;
        voice.instrument_skill = 0;
        let voice = music::quote(SongId::new(419).unwrap(), voice).unwrap();
        assert!(legacy
            .expanded_mut(&mut overflow)
            .apply_beneficial(BuffTarget::Enemy(key), enemy(native[0], 3), voice)
            .unwrap());
        assert_eq!(legacy.expanded(&overflow).beneficial_songs().count(), 1);
        assert_eq!(
            legacy.expanded(&overflow).enemy_modifiers(key).haste,
            voice.power as u8
        );
        assert!(!legacy
            .expanded_mut(&mut overflow)
            .apply_beneficial(BuffTarget::Enemy(key), enemy(native[0], 3), q(378))
            .unwrap());
        assert!(legacy.expanded_mut(&mut overflow).retire(key).unwrap());
        assert!(overflow.used());
        assert!(overflow.is_empty());
        assert_eq!(overflow.world(), Some(WORLD));
        assert_eq!(
            Overflow::decode(&overflow.encode(&legacy).unwrap(), &legacy).unwrap(),
            overflow
        );
    }
    #[test]
    fn bard_expanded_buff_lock_weaker_refusal_shortest_replacement_and_mazurka_exclusion() {
        let (mut legacy, mut overflow) = fields();
        let native = keys(&mut legacy, &mut overflow, 13);
        let key = native[11];
        let target = BuffTarget::Enemy(key);
        assert!(legacy
            .expanded_mut(&mut overflow)
            .apply_beneficial(target, enemy(native[0], 1), q(389))
            .unwrap());
        assert!(legacy
            .expanded_mut(&mut overflow)
            .apply_beneficial(target, enemy(native[0], 2), q(394))
            .unwrap());
        let before = (legacy, overflow.clone());
        let mut voice = capture();
        voice.instrument = None;
        voice.instrument_skill = 0;
        voice.singing = 0;
        let weak = music::quote(SongId::new(389).unwrap(), voice).unwrap();
        assert!(!legacy
            .expanded_mut(&mut overflow)
            .apply_beneficial(target, enemy(native[0], 3), weak)
            .unwrap());
        assert_eq!(
            (legacy, overflow.clone()),
            before,
            "a refused voice song must not clear the other slot or mark a release"
        );
        let mut strong = capture();
        strong.soul_voice = true;
        let strong = music::quote(SongId::new(389).unwrap(), strong).unwrap();
        assert!(
            !legacy
                .expanded_mut(&mut overflow)
                .apply_beneficial(target, enemy(native[0], 3), strong)
                .unwrap(),
            "the same-ID120-second lock still refuses higher potency"
        );
        let wait = q(389).duration - 7199;
        for _ in 0..wait {
            legacy.expanded_mut(&mut overflow).tick([true; 7]).unwrap();
        }
        assert!(legacy
            .expanded_mut(&mut overflow)
            .apply_beneficial(target, enemy(native[0], 3), strong)
            .unwrap());
        let before = legacy.expanded(&overflow).slots(target).unwrap();
        let replace = insertion_slot(&before);
        let retained = before.effects[1 - replace].unwrap().quote.song;
        assert!(legacy
            .expanded_mut(&mut overflow)
            .apply_beneficial(target, enemy(native[0], 4), q(419))
            .unwrap());
        let after = legacy.expanded(&overflow).slots(target).unwrap();
        assert_eq!(
            after.effects[replace].unwrap().quote.song,
            SongId::new(419).unwrap()
        );
        assert_eq!(after.effects[1 - replace].unwrap().quote.song, retained);
        let mazurka = BuffTarget::Enemy(native[12]);
        assert!(legacy
            .expanded_mut(&mut overflow)
            .apply_beneficial(mazurka, enemy(native[0], 5), q(465))
            .unwrap());
        let before = (legacy, overflow.clone());
        assert!(!legacy
            .expanded_mut(&mut overflow)
            .apply_beneficial(mazurka, enemy(native[0], 6), q(467))
            .unwrap());
        assert_eq!((legacy, overflow.clone()), before);
        assert_eq!(
            legacy
                .expanded(&overflow)
                .enemy_modifiers(native[12])
                .move_percent,
            q(465).power as u8
        );
    }
    #[test]
    fn bard_expanded_expiry_keeps_release_watermarks_and_first_world_mismatch_rolls_back() {
        let (mut legacy, mut overflow) = fields();
        let native = keys(&mut legacy, &mut overflow, 12);
        let key = native[11];
        legacy
            .expanded_mut(&mut overflow)
            .apply_hostile(key, origin(20), q(368), 4)
            .unwrap();
        for _ in 0..q(368).duration / 4 {
            legacy.expanded_mut(&mut overflow).tick([true; 7]).unwrap();
        }
        assert_eq!(legacy.expanded(&overflow).harmful_songs().count(), 0);
        assert!(!legacy
            .expanded(&overflow)
            .hostile_release_fresh(key, origin(20))
            .unwrap());
        assert_eq!(legacy.expanded(&overflow).keys().count(), 12);
        let cold = Overflow::decode(&overflow.encode(&legacy).unwrap(), &legacy).unwrap();
        assert!(!legacy
            .expanded(&cold)
            .hostile_release_fresh(key, origin(20))
            .unwrap());
        let (mut legacy, mut overflow) = fields();
        for id in 1..=11 {
            legacy.ensure_key(Target::Enemy(id), (4, 8)).unwrap();
        }
        let before = (legacy, overflow.clone());
        assert!(legacy
            .expanded_mut(&mut overflow)
            .ensure_key(Target::Enemy(12), WORLD)
            .is_err());
        assert_eq!((legacy, overflow), before);
    }
    #[test]
    fn bard_expanded_native_epoch_aliases_refuse_but_actual_character_merge_keeps_distinct_lives() {
        let (mut legacy, mut overflow) = fields();
        let native = keys(&mut legacy, &mut overflow, 13);
        let mut cross_lane = overflow.clone();
        Arc::make_mut(&mut cross_lane.data).pairs[0].harmful.key = Some(Key {
            epoch: native[0].epoch,
            ..native[11]
        });
        assert!(legacy.expanded(&cross_lane).validate().is_err());
        assert!(cross_lane.encode(&legacy).is_err());
        let (mut character, _) = fields();
        for id in 100..111 {
            character.ensure_key(Target::Enemy(id), (40, 80)).unwrap();
        }
        let friendly = character
            .ensure_key(Target::Friendly(Recipient::Player), (40, 80))
            .unwrap();
        assert_eq!(friendly.epoch, native[11].epoch);
        character
            .ensure_key(
                Target::Friendly(Recipient::PlayerPet { generation: 1 }),
                (40, 80),
            )
            .unwrap();
        character
            .ensure_key(
                Target::Friendly(Recipient::Companion(Member::ALL[0])),
                (40, 80),
            )
            .unwrap();
        character.sample_percentile().unwrap();
        let mut merged = legacy.with_character_from(&character);
        assert_eq!(merged.character(), character.character());
        merged.expanded(&overflow).validate_world(WORLD).unwrap();
        let max_epoch = legacy.counters().0.max(character.counters().0);
        let mut merged_overflow = overflow.clone();
        let next = merged
            .expanded_mut(&mut merged_overflow)
            .ensure_key(Target::Enemy(14), WORLD)
            .unwrap();
        assert!(next.epoch > max_epoch);
        assert_eq!(merged.counters().1, character.counters().1);
        assert_eq!(
            merged
                .expanded(&merged_overflow)
                .keys()
                .filter(|key| key.epoch == friendly.epoch)
                .count(),
            2
        );
        let mut hostile_alias = legacy;
        let pet = hostile_alias
            .ensure_key(
                Target::Friendly(Recipient::HostilePet {
                    owner: 900,
                    generation: 1,
                }),
                WORLD,
            )
            .unwrap();
        let i = hostile_alias.key_index(pet).unwrap();
        hostile_alias.harmful[i].key = Some(Key {
            epoch: native[11].epoch,
            ..pet
        });
        assert!(hostile_alias.expanded(&overflow).validate().is_err());
        let mut cross_overflow = overflow.clone();
        Arc::make_mut(&mut cross_overflow.data).pairs[1].harmful.key = Some(Key {
            epoch: native[11].epoch,
            ..native[12]
        });
        assert!(legacy.expanded(&cross_overflow).validate().is_err());
        let mut bytes = overflow.encode(&legacy).unwrap();
        let epoch_at = HEADER + PAIR_SIZE + SLOT_SIZE + 32;
        bytes[epoch_at..epoch_at + 8].copy_from_slice(&native[11].epoch.to_le_bytes());
        assert!(Overflow::decode(&bytes, &legacy).is_err());
        // No overflow means exactly the predecessor validator, including its
        // permitted historical equal epochs across distinct typed categories.
        let mut old = Field::default();
        old.adopt();
        let key = old.ensure_key(Target::Enemy(1), WORLD).unwrap();
        let friendly = old
            .ensure_key(Target::Friendly(Recipient::Player), WORLD)
            .unwrap();
        let i = old.key_index(friendly).unwrap();
        old.harmful[i].key = Some(Key {
            epoch: key.epoch,
            ..friendly
        });
        old.validate().unwrap();
        old.expanded(&Overflow::default()).validate().unwrap();
        let before = (legacy, overflow.clone());
        assert!(legacy
            .expanded_mut(&mut overflow)
            .ensure_key(native[11].target, WORLD)
            .is_ok());
        assert_eq!((legacy, overflow), before);
    }
}
