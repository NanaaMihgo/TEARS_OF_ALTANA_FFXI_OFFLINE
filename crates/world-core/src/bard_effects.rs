//! Standalone captured Bard effects. Actual HP/MP, combat, movement, PET and
//! revival work belongs to the authority; these values never admit the job.
use crate::{
    bard_catalog::{self as catalog, Ailment, Element, Family, SongId, TargetKind},
    bard_music::{self as music, Key, Origin, Quote, Source},
    party::Member,
    pets::{Recipient, Target},
};

pub const SOURCE: &str = include_str!("../content/campaign/bard-effects.txt");
pub const RECORD_SIZE: usize = 24576;

pub mod expanded;
const MAGIC: &[u8; 8] = b"FFXIBFX1";
const EFFECT_SIZE: usize = 128;
const SLOT_SIZE: usize = 272;
const ROW_SIZE: usize = 576;
const FRIENDLY_AT: usize = 64;
const NATIVE_AT: usize = FRIENDLY_AT + 7 * SLOT_SIZE;
const HARMFUL_AT: usize = NATIVE_AT + 11 * SLOT_SIZE;
const RECOVERY_AT: usize = HARMFUL_AT + 20 * ROW_SIZE;
const USED_SIZE: usize = RECOVERY_AT + 7 * 48;
const POLICY: [&str; 15] = [
    "FFXI_BARD_EFFECTS 1",
    "record BFX1 revision1 fixed24576 standalone zero-unadopted identity-music-and-policy canonical-little-endian zero-padding",
    "layout header64 friendly7x272 native11x272 harmful20x576 recovery7x48 used16816",
    "policy harmful-native0-10 character11-17 playerpet18 hostilepet19 explicit-retire monotonic-epoch no-generation-reuse",
    "policy source-channel-replay-watermarks player-enemy retained-through-expiry-dispel-KO retired-with-life monotonic-release-per-channel",
    "policy beneficial-two-slots voice-one-success-clears-other exact-ID-lock-at7200ticks weaker-power-refused stronger-or-longer-refresh shortest-remaining-distinct-replacement stable-slot-ties",
    "policy distinct-tiers-stack Mazurka-exclusive weaker-Mazurka-refused successful-same-ID-refresh-preserves-pulse-decay",
    "policy hostile-independent-Requiem-Lullaby-Elegy-Threnody weaker-Requiem-Elegy-tiers-refused Lullaby-no-refresh alternate-Threnody-replaces same-family-refresh-preserves-phase resist-duration-divisor1-2-4",
    "policy resources-relative180 decay-relative600 refresh-phase-anchors-exact-elapsed-power no-bank-ineligible-pulses expiry-boundary-pulse actual-hp-mp-consumer-required native-Paeon-heal no-native-MP-grant",
    "policy modifiers-saturating-sums haste-cap43 ailment-cap95 enmity-cap50 movement-strongest attributes-STR-DEX-VIT-AGI-INT-MND-CHR",
    "policy KO-latch-Hymnus-origin-grade-before-clear recovery-survives-retire single-consumption explicit-clear-removes-credit no-forged-Reraise",
    "policy charm-move-empty-destination-exact-effects-phases-watermarks no-buff-transfer atomic-capacity-refusal",
    "policy RNG-splitmix64-counter maximum-u64-refuses zero-chance-no-draw chance0-100 no-read-or-tick-roll",
    "policy character-merge-friendly-buffs-recovery-character-harmful world-retains-native-hostilepet max-epoch-draw no-implicit-live-adoption",
    "scope no-HP-MP-stat-movement-enmity-revival-PET-authority no-job-admission no-live-save-layout-change",
];

pub fn identity() -> u64 {
    let mut bytes = SOURCE.as_bytes().to_vec();
    bytes.extend_from_slice(&music::identity().to_le_bytes());
    crate::area::fingerprint(&bytes)
}
pub fn validate_definition() -> Result<(), String> {
    music::validate_definition()?;
    if SOURCE.lines().ne(POLICY) || USED_SIZE != 16816 || USED_SIZE > RECORD_SIZE {
        return Err("Unknown Bard effects policy".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuffTarget {
    Friendly(Recipient),
    Enemy(Key),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub attributes: [i16; 7],
    pub attack: u16,
    pub defense: u16,
    pub accuracy: u16,
    pub ranged_accuracy: u16,
    pub evasion: u16,
    pub haste: u8,
    pub move_percent: u8,
    pub resistance: [u16; 8],
    pub ailment_chance: [u8; 7],
    pub enmity_loss_reduction: u8,
    pub enmity_gain_reduction: u8,
    pub recovery: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recovery {
    pub origin: Origin,
    pub grade: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pulse {
    Resources {
        recipient: Recipient,
        hp: u16,
        mp: u16,
        origin: Origin,
    },
    Damage {
        key: Key,
        amount: u16,
        origin: Origin,
    },
    EnemyHeal {
        key: Key,
        hp: u16,
        origin: Origin,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Effect {
    origin: Origin,
    quote: Quote,
    remaining: u32,
    pulse: u16,
    decay: u16,
    power: u16,
    divisor: u8,
    pulse_anchor: u16,
    decay_anchor: u16,
}
impl Effect {
    fn new(origin: Origin, quote: Quote, divisor: u8) -> Self {
        Self {
            origin,
            quote,
            remaining: quote.duration / u32::from(divisor),
            pulse: quote.pulse,
            decay: quote.decay,
            power: quote.power,
            divisor,
            pulse_anchor: quote.pulse,
            decay_anchor: quote.decay,
        }
    }
    fn validate(self, harmful: bool) -> Result<(), String> {
        self.origin.validate()?;
        self.quote.validate()?;
        let d = catalog::definition(self.quote.song);
        if (harmful && harm_slot(d.family).is_none())
            || (!harmful && !beneficial(d.target))
            || !matches!(self.divisor, 1 | 2 | 4)
            || (!harmful && self.divisor != 1)
            || self.remaining == 0
            || self.remaining > self.quote.duration / u32::from(self.divisor)
            || !phase_valid(self.pulse, self.quote.pulse)
            || !phase_valid(self.decay, self.quote.decay)
            || !phase_valid(self.pulse_anchor, self.quote.pulse)
            || !phase_valid(self.decay_anchor, self.quote.decay)
            || self.power < self.quote.min_power
            || self.power > self.quote.power
            || (self.quote.decay == 0 && self.power != self.quote.power)
            || (self.quote.decay > 0
                && !(self.quote.power - self.power).is_multiple_of(self.quote.min_power))
        {
            return Err("Invalid retained Bard effect".into());
        }
        let elapsed = self.quote.duration / u32::from(self.divisor) - self.remaining;
        let steps = if self.decay_anchor > 0 && elapsed >= u32::from(self.decay_anchor) {
            1 + (elapsed - u32::from(self.decay_anchor)) / u32::from(self.quote.decay)
        } else {
            0
        };
        let power = u32::from(self.quote.power)
            .saturating_sub(steps * u32::from(self.quote.min_power))
            .max(u32::from(self.quote.min_power)) as u16;
        if self.pulse != phase_after(self.pulse_anchor, self.quote.pulse, elapsed)
            || self.decay != phase_after(self.decay_anchor, self.quote.decay, elapsed)
            || self.power != power
        {
            return Err("Bard effect phase/power disagrees with elapsed lifetime".into());
        }
        Ok(())
    }
    /// Successful refresh preserves the old relative work phases; replay does
    /// not reach this function. A new named song starts its own phases.
    fn refreshed(self, mut replacement: Self) -> Self {
        if self.pulse > 0 && replacement.pulse > 0 {
            replacement.pulse = self.pulse;
        }
        if self.decay > 0 && replacement.decay > 0 {
            replacement.decay = self.decay;
        }
        replacement.pulse_anchor = replacement.pulse;
        replacement.decay_anchor = replacement.decay;
        replacement
    }
    fn advance(&mut self) -> bool {
        if self.decay > 0 {
            self.decay -= 1;
            if self.decay == 0 {
                self.power = self
                    .power
                    .saturating_sub(self.quote.min_power)
                    .max(self.quote.min_power);
                self.decay = self.quote.decay;
            }
        }
        let pulse = if self.pulse > 0 {
            self.pulse -= 1;
            if self.pulse == 0 {
                self.pulse = self.quote.pulse;
                true
            } else {
                false
            }
        } else {
            false
        };
        self.remaining -= 1;
        pulse
    }
}
fn phase_valid(phase: u16, period: u16) -> bool {
    if period == 0 {
        phase == 0
    } else {
        phase > 0 && phase <= period
    }
}
fn phase_after(anchor: u16, period: u16, elapsed: u32) -> u16 {
    if period == 0 {
        0
    } else if elapsed < u32::from(anchor) {
        anchor - elapsed as u16
    } else {
        period - ((elapsed - u32::from(anchor)) % u32::from(period)) as u16
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Slots {
    marks: [u64; 2],
    effects: [Option<Effect>; 2],
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Harmful {
    key: Option<Key>,
    marks: [u64; 2],
    effects: [Option<Effect>; 4],
}

/// Fixed capacities are deliberate. Callers retire the actual old life before
/// allocating its successor; neither keys nor effects silently evict a victim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    adopted: bool,
    epoch: u64,
    draws: u64,
    friendly: [Slots; 7],
    native: [Slots; 11],
    harmful: [Harmful; 20],
    recoveries: [Option<Recovery>; 7],
}
/// Equality-only character projection. Native/hostile-pet effects and allocator
/// counters remain world state; character harmful rows include the player pet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Character {
    adopted: bool,
    friendly: [Slots; 7],
    recoveries: [Option<Recovery>; 7],
    harmful: [Harmful; 8],
}
impl Field {
    pub fn adopted(&self) -> bool {
        self.adopted
    }
    pub fn used(&self) -> bool {
        *self != Self::default()
    }
    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.harmful.iter().filter_map(|row| row.key)
    }
    /// Occupied effects only: keys and replay marks are inert history, not
    /// proof that a live consumer is needed. Layout and identity stay exact.
    pub fn beneficial_songs(&self) -> impl Iterator<Item = (BuffTarget, SongId)> + '_ {
        let friendly = self.friendly.iter().enumerate().flat_map(|(i, slots)| {
            slots
                .effects
                .iter()
                .flatten()
                .map(move |effect| (BuffTarget::Friendly(recipient(i)), effect.quote.song))
        });
        let native = self.native.iter().enumerate().flat_map(move |(i, slots)| {
            slots.effects.iter().flatten().filter_map(move |effect| {
                self.harmful[i]
                    .key
                    .map(|key| (BuffTarget::Enemy(key), effect.quote.song))
            })
        });
        friendly.chain(native)
    }
    /// The songs on the player and the ticks each has left.
    pub fn player_songs(&self) -> impl Iterator<Item = (SongId, u32)> + '_ {
        self.friendly.iter().enumerate().flat_map(|(i, slots)| {
            slots
                .effects
                .iter()
                .flatten()
                .filter(move |_| recipient(i) == Recipient::Player)
                .map(|e| (e.quote.song, e.remaining))
        })
    }
    pub fn harmful_songs(&self) -> impl Iterator<Item = (Key, SongId)> + '_ {
        self.harmful_effects().map(|(key, song, _)| (key, song))
    }
    /// Active harmful work with its exact captured source, in the same stable
    /// recipient/family order as harmful_songs. Inert replay marks are omitted.
    pub fn harmful_effects(&self) -> impl Iterator<Item = (Key, SongId, Origin)> + '_ {
        self.harmful.iter().flat_map(|row| {
            row.effects.iter().flatten().filter_map(move |effect| {
                row.key.map(|key| (key, effect.quote.song, effect.origin))
            })
        })
    }
    pub fn character(&self) -> Character {
        Character {
            adopted: self.adopted,
            friendly: self.friendly,
            recoveries: self.recoveries,
            harmful: std::array::from_fn(|i| self.harmful[11 + i]),
        }
    }
    pub fn counters(&self) -> (u64, u64) {
        (self.epoch, self.draws)
    }
    pub fn adopt(&mut self) -> bool {
        let changed = !self.adopted;
        self.adopted = true;
        changed
    }
    fn require_adopted(&self) -> Result<(), String> {
        if self.adopted {
            Ok(())
        } else {
            Err("Bard effects not adopted".into())
        }
    }
    fn key_index(&self, key: Key) -> Option<usize> {
        self.harmful.iter().position(|r| r.key == Some(key))
    }
    pub fn ensure_key(&mut self, target: Target, world: (u64, u64)) -> Result<Key, String> {
        self.require_adopted()?;
        let world_bound = matches!(
            target,
            Target::Enemy(_) | Target::Friendly(Recipient::HostilePet { .. })
        );
        let (scene, population) = if world_bound { world } else { (0, 0) };
        if let Some(row) = self
            .harmful
            .iter()
            .find(|r| r.key.is_some_and(|k| k.target == target))
        {
            let key = row.key.unwrap();
            if key.scene == scene && key.population == population {
                return Ok(key);
            }
            return Err("Retire Bard recipient before world replacement".into());
        }
        let slot = match target {
            Target::Enemy(_) => (0..11)
                .find(|i| self.harmful[*i].key.is_none())
                .ok_or("Bard native recipient capacity exhausted")?,
            Target::Friendly(Recipient::Player | Recipient::Companion(_)) => {
                11 + friendly_index(match target {
                    Target::Friendly(r) => r,
                    _ => unreachable!(),
                })
                .ok_or("Invalid friendly Bard recipient")?
            }
            Target::Friendly(Recipient::PlayerPet { .. }) => 18,
            Target::Friendly(Recipient::HostilePet { .. }) => 19,
        };
        if self.harmful[slot].key.is_some() {
            return Err("Retire Bard pet generation before replacement".into());
        }
        let epoch = self
            .epoch
            .checked_add(1)
            .ok_or("Bard life counter exhausted")?;
        let key = Key {
            target,
            scene,
            population,
            epoch,
        };
        key.validate()?;
        self.harmful[slot].key = Some(key);
        self.epoch = epoch;
        Ok(key)
    }
    pub fn retire(&mut self, key: Key) {
        if let Some(i) = self.key_index(key) {
            self.harmful[i] = Harmful::default();
            if i < 11 {
                self.native[i] = Slots::default();
            } else if i < 18 {
                self.friendly[i - 11] = Slots::default();
            }
            // A latched KO opportunity is character-owned, not the old body's
            // lifetime. Explicit dismissal uses clear_friendly instead.
        }
    }
    pub fn move_debuffs(&mut self, old: Key, new: Key) -> Result<(), String> {
        self.require_adopted()?;
        let src = self.key_index(old).ok_or("Missing Bard transfer source")?;
        let dst = self
            .key_index(new)
            .ok_or("Missing Bard transfer destination")?;
        if src == dst {
            return Ok(());
        }
        if self.harmful[dst].effects.iter().any(Option::is_some) {
            return Err("Bard transfer destination has retained effects".into());
        }
        let row = self.harmful[src];
        // Preserve previous destination high-water marks as well as the moved
        // receipt, so transferring an empty body never reopens replay.
        for (dst_mark, src_mark) in self.harmful[dst].marks.iter_mut().zip(row.marks) {
            *dst_mark = (*dst_mark).max(src_mark);
        }
        self.harmful[dst].effects = row.effects;
        self.harmful[src].effects = [None; 4];
        Ok(())
    }
    fn slots(&self, target: BuffTarget) -> Option<&Slots> {
        match target {
            BuffTarget::Friendly(r) => friendly_index(r).map(|i| &self.friendly[i]),
            BuffTarget::Enemy(key) => self
                .key_index(key)
                .filter(|i| *i < 11)
                .map(|i| &self.native[i]),
        }
    }
    fn slots_mut(&mut self, target: BuffTarget) -> Option<&mut Slots> {
        match target {
            BuffTarget::Friendly(r) => friendly_index(r).map(|i| &mut self.friendly[i]),
            BuffTarget::Enemy(key) => self
                .key_index(key)
                .filter(|i| *i < 11)
                .map(|i| &mut self.native[i]),
        }
    }
    pub fn apply_beneficial(
        &mut self,
        target: BuffTarget,
        origin: Origin,
        quote: Quote,
    ) -> Result<bool, String> {
        self.require_adopted()?;
        validate_beneficial(target, origin, quote)?;
        let slots = self
            .slots_mut(target)
            .ok_or("Missing Bard buff recipient life")?;
        apply_slots(slots, origin, quote)
    }
    /// Inspect the recipient life's existing source-channel watermark before
    /// drawing resistance or invoking an effectless hostile consumer.
    pub fn hostile_release_fresh(&self, key: Key, origin: Origin) -> Result<bool, String> {
        self.require_adopted()?;
        key.validate()?;
        origin.validate()?;
        let i = self
            .key_index(key)
            .ok_or("Missing Bard harmful recipient life")?;
        Ok(origin.serial > self.harmful[i].marks[channel(origin)])
    }
    /// Claim one current release without allocating, replacing or clearing any
    /// effect. Lasting effects retain their own existing admission semantics.
    pub fn consume_hostile_release(&mut self, key: Key, origin: Origin) -> Result<bool, String> {
        if !self.hostile_release_fresh(key, origin)? {
            return Ok(false);
        }
        let i = self
            .key_index(key)
            .expect("validated Bard harmful recipient life");
        self.harmful[i].marks[channel(origin)] = origin.serial;
        Ok(true)
    }
    pub fn apply_hostile(
        &mut self,
        key: Key,
        origin: Origin,
        quote: Quote,
        divisor: u8,
    ) -> Result<bool, String> {
        self.require_adopted()?;
        let slot = validate_hostile(key, origin, quote, divisor)?;
        let i = self
            .key_index(key)
            .ok_or("Missing Bard harmful recipient life")?;
        apply_row(&mut self.harmful[i], origin, quote, divisor, slot)
    }
    pub fn modifiers(&self, recipient: Recipient) -> Modifiers {
        friendly_index(recipient).map_or_else(Modifiers::default, |i| project(self.friendly[i]))
    }
    pub fn enemy_modifiers(&self, key: Key) -> Modifiers {
        self.slots(BuffTarget::Enemy(key))
            .copied()
            .map_or_else(Modifiers::default, project)
    }
    pub fn slow(&self, key: Key) -> u16 {
        self.harmful_effect(key, 2).map_or(0, |e| e.power)
    }
    pub fn sleep(&self, key: Key) -> u32 {
        self.harmful_effect(key, 1).map_or(0, |e| e.remaining)
    }
    pub fn element_down(&self, key: Key, element: Element) -> u16 {
        self.harmful_effect(key, 3)
            .filter(|e| catalog::definition(e.quote.song).affected_element == Some(element))
            .map_or(0, |e| e.power)
    }
    fn harmful_effect(&self, key: Key, slot: usize) -> Option<Effect> {
        self.key_index(key)
            .and_then(|i| self.harmful[i].effects[slot])
    }
    pub fn wake(&mut self, key: Key) {
        if let Some(i) = self.key_index(key) {
            self.harmful[i].effects[1] = None;
        }
    }
    pub fn dispel_one(&mut self, target: BuffTarget) -> bool {
        let Some(slots) = self.slots_mut(target) else {
            return false;
        };
        let i = slots
            .effects
            .iter()
            .enumerate()
            .filter_map(|(i, e)| e.map(|e| (i, e.remaining)))
            .min_by_key(|(i, remaining)| (*remaining, *i))
            .map(|(i, _)| i);
        if let Some(i) = i {
            slots.effects[i] = None;
            true
        } else {
            false
        }
    }
    pub fn tick(&mut self, eligible: [bool; 7]) -> Result<Vec<Pulse>, String> {
        self.validate()?;
        let mut out = Vec::new();
        for (i, slots) in self.friendly.iter_mut().enumerate() {
            for effect in &mut slots.effects {
                if let Some(e) = effect {
                    let pulse = e.advance();
                    if pulse && eligible[i] {
                        let (hp, mp) = match catalog::definition(e.quote.song).family {
                            Family::Paeon => (e.power, 0),
                            Family::Ballad => (0, e.power),
                            _ => (0, 0),
                        };
                        if hp > 0 || mp > 0 {
                            out.push(Pulse::Resources {
                                recipient: recipient(i),
                                hp,
                                mp,
                                origin: e.origin,
                            });
                        }
                    }
                    if e.remaining == 0 {
                        *effect = None;
                    }
                }
            }
        }
        for (i, slots) in self.native.iter_mut().enumerate() {
            advance_native(slots, self.harmful[i].key, &mut out)?;
        }
        for row in &mut self.harmful {
            advance_harmful(row, eligible, &mut out)?;
        }
        Ok(out)
    }
    pub fn on_friendly_ko(&mut self, recipient: Recipient) {
        let Some(i) = friendly_index(recipient) else {
            return;
        };
        // A second callback for this same death cannot mint another credit.
        if self.recoveries[i].is_none() {
            self.recoveries[i] = self.friendly[i]
                .effects
                .iter()
                .flatten()
                .filter(|e| catalog::definition(e.quote.song).family == Family::Hymnus)
                .max_by_key(|e| (e.quote.recovery, e.origin.serial))
                .map(|e| Recovery {
                    origin: e.origin,
                    grade: e.quote.recovery,
                });
        }
        self.friendly[i].effects = [None; 2];
        self.harmful[11 + i].effects = [None; 4];
    }
    pub fn recovery(&self, recipient: Recipient) -> Option<Recovery> {
        friendly_index(recipient).and_then(|i| self.recoveries[i])
    }
    pub fn take_recovery(&mut self, recipient: Recipient) -> Option<Recovery> {
        friendly_index(recipient).and_then(|i| self.recoveries[i].take())
    }
    pub fn clear_friendly(&mut self, recipient: Recipient) {
        if let Some(i) = friendly_index(recipient) {
            self.friendly[i] = Slots::default();
            self.harmful[11 + i] = Harmful::default();
            self.recoveries[i] = None;
        }
    }
    pub fn sample_percent(&mut self, chance: u8) -> Result<bool, String> {
        self.require_adopted()?;
        if chance > 100 {
            return Err("Bard chance exceeds100percent".into());
        }
        if chance == 0 {
            return Ok(false);
        }
        Ok(self.sample_percentile()? < chance)
    }
    /// One percentile from the existing SplitMix draw stream. Queries and
    /// rejected/zero-chance actions must not call this payment primitive.
    pub fn sample_percentile(&mut self) -> Result<u8, String> {
        self.require_adopted()?;
        let draw = self
            .draws
            .checked_add(1)
            .ok_or("Bard random draw counter exhausted")?;
        let mut n = draw.wrapping_add(0x9e3779b97f4a7c15);
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
        n ^= n >> 31;
        self.draws = draw;
        Ok((n % 100) as u8)
    }
    pub fn with_character_from(&self, other: &Self) -> Self {
        let mut out = *self;
        out.adopted |= other.adopted;
        out.epoch = out.epoch.max(other.epoch);
        out.draws = out.draws.max(other.draws);
        out.friendly = other.friendly;
        out.recoveries = other.recoveries;
        out.harmful[11..19].copy_from_slice(&other.harmful[11..19]);
        out
    }
    pub fn validate(&self) -> Result<(), String> {
        if !self.adopted {
            return if !self.used() {
                Ok(())
            } else {
                Err("Unadopted Bard field has state".into())
            };
        }
        for (i, row) in self.harmful.iter().enumerate() {
            if let Some(key) = row.key {
                key.validate()?;
                if key.epoch > self.epoch || !row_category(i, key.target) {
                    return Err("Bard life in wrong category".into());
                }
                for old in &self.harmful[..i] {
                    if old.key.is_some_and(|old| old.target == key.target) {
                        return Err("Duplicate Bard recipient life".into());
                    }
                }
            } else if *row != Harmful::default() {
                return Err("Bard harmful state lacks life".into());
            }
            for (slot, effect) in row.effects.iter().enumerate() {
                if let Some(e) = effect {
                    e.validate(true)?;
                    if harm_slot(catalog::definition(e.quote.song).family) != Some(slot)
                        || e.origin.serial > row.marks[channel(e.origin)]
                    {
                        return Err("Bard harmful receipt mismatch".into());
                    }
                }
            }
        }
        for (i, slots) in self.friendly.iter().chain(self.native.iter()).enumerate() {
            if i >= 7 && self.harmful[i - 7].key.is_none() && *slots != Slots::default() {
                return Err("Bard native buffs lack their life".into());
            }
            for e in slots.effects.iter().flatten() {
                e.validate(false)?;
                if e.origin.serial > slots.marks[channel(e.origin)]
                    || (i < 7) != matches!(e.origin.source, Source::Player)
                    || (i >= 7 && catalog::definition(e.quote.song).family == Family::Hymnus)
                {
                    return Err("Bard beneficial receipt side mismatch".into());
                }
            }
            if let [Some(a), Some(b)] = slots.effects {
                if a.quote.song == b.quote.song
                    || (catalog::definition(a.quote.song).family == Family::Mazurka
                        && catalog::definition(b.quote.song).family == Family::Mazurka)
                {
                    return Err("Duplicate/exclusive Bard buffs".into());
                }
            }
        }
        for r in self.recoveries.iter().flatten() {
            r.origin.validate()?;
            if !(1..=2).contains(&r.grade) || r.origin.source != Source::Player {
                return Err("Invalid Bard recovery provenance".into());
            }
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.adopted {
            return Ok(b);
        }
        b[..8].copy_from_slice(MAGIC);
        put16(&mut b, 8, 1);
        b[10] = 1;
        put64(&mut b, 16, identity());
        put64(&mut b, 24, self.epoch);
        put64(&mut b, 32, self.draws);
        for (i, slots) in self.friendly.iter().enumerate() {
            encode_slots(&mut b[FRIENDLY_AT + i * SLOT_SIZE..][..SLOT_SIZE], *slots)?;
        }
        for (i, slots) in self.native.iter().enumerate() {
            encode_slots(&mut b[NATIVE_AT + i * SLOT_SIZE..][..SLOT_SIZE], *slots)?;
        }
        for (i, row) in self.harmful.iter().enumerate() {
            let r = &mut b[HARMFUL_AT + i * ROW_SIZE..][..ROW_SIZE];
            if let Some(key) = row.key {
                r[..48].copy_from_slice(&key.encode()?);
            }
            put64(r, 48, row.marks[0]);
            put64(r, 56, row.marks[1]);
            for (j, e) in row.effects.iter().enumerate() {
                encode_effect(&mut r[64 + j * EFFECT_SIZE..][..EFFECT_SIZE], *e)?;
            }
        }
        for (i, recovery) in self.recoveries.iter().enumerate() {
            if let Some(r) = recovery {
                let at = RECOVERY_AT + i * 48;
                b[at..at + 40].copy_from_slice(&r.origin.encode()?);
                b[at + 40] = r.grade;
            }
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Wrong Bard field extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..8] != MAGIC || get16(b, 8) != 1 || b[10] != 1 || get64(b, 16) != identity() {
            return Err("Unknown Bard field identity/revision".into());
        }
        let mut out = Self {
            adopted: true,
            epoch: get64(b, 24),
            draws: get64(b, 32),
            ..Self::default()
        };
        for (i, slots) in out.friendly.iter_mut().enumerate() {
            *slots = decode_slots(&b[FRIENDLY_AT + i * SLOT_SIZE..][..SLOT_SIZE])?;
        }
        for (i, slots) in out.native.iter_mut().enumerate() {
            *slots = decode_slots(&b[NATIVE_AT + i * SLOT_SIZE..][..SLOT_SIZE])?;
        }
        for (i, row) in out.harmful.iter_mut().enumerate() {
            let r = &b[HARMFUL_AT + i * ROW_SIZE..][..ROW_SIZE];
            row.key = if r[..48].iter().all(|v| *v == 0) {
                None
            } else {
                Some(Key::decode(&r[..48])?)
            };
            row.marks = [get64(r, 48), get64(r, 56)];
            for (j, e) in row.effects.iter_mut().enumerate() {
                *e = decode_effect(&r[64 + j * EFFECT_SIZE..][..EFFECT_SIZE])?;
            }
        }
        for (i, recovery) in out.recoveries.iter_mut().enumerate() {
            let r = &b[RECOVERY_AT + i * 48..][..48];
            if r.iter().any(|v| *v != 0) {
                *recovery = Some(Recovery {
                    origin: Origin::decode(&r[..40])?,
                    grade: r[40],
                });
            }
        }
        if out.encode()?.as_slice() != b {
            return Err("Noncanonical Bard field; preserve state".into());
        }
        Ok(out)
    }
}

fn validate_beneficial(target: BuffTarget, origin: Origin, quote: Quote) -> Result<(), String> {
    origin.validate()?;
    quote.validate()?;
    let d = catalog::definition(quote.song);
    if !beneficial(d.target) {
        return Err("Hostile song cannot occupy a Bard buff slot".into());
    }
    match (target, origin.source) {
        (BuffTarget::Friendly(r), Source::Player) if friendly_index(r).is_some() => {}
        (BuffTarget::Enemy(k), Source::Enemy(_)) if matches!(k.target, Target::Enemy(_)) => {
            k.validate()?;
            // No NPC Hymnus consumer is admitted by this standalone field.
            if d.family == Family::Hymnus {
                return Err("Enemy Hymnus recovery is not admitted".into());
            }
        }
        _ => return Err("Wrong Bard beneficial source/recipient side".into()),
    }
    Ok(())
}
fn apply_slots(slots: &mut Slots, origin: Origin, quote: Quote) -> Result<bool, String> {
    let d = catalog::definition(quote.song);
    let channel = channel(origin);
    if origin.serial <= slots.marks[channel] {
        return Ok(false);
    }
    let incoming = Effect::new(origin, quote, 1);
    let exact = slots
        .effects
        .iter()
        .position(|e| e.is_some_and(|e| e.quote.song == quote.song));
    let replace = if let Some(i) = exact {
        let old = slots.effects[i].unwrap();
        if old.remaining >= 7200
            || quote.power < old.power
            || quote.recovery < old.quote.recovery
            || (quote.power <= old.power
                && quote.recovery <= old.quote.recovery
                && quote.duration <= old.remaining)
        {
            return Ok(false);
        }
        i
    } else if d.family == Family::Mazurka {
        if let Some(i) = slots.effects.iter().position(|e| {
            e.is_some_and(|e| catalog::definition(e.quote.song).family == Family::Mazurka)
        }) {
            if quote.power < slots.effects[i].unwrap().power {
                return Ok(false);
            }
            i
        } else {
            insertion_slot(slots)
        }
    } else {
        insertion_slot(slots)
    };
    let admitted = if exact == Some(replace) {
        slots.effects[replace].unwrap().refreshed(incoming)
    } else {
        incoming
    };
    if quote.capacity == 1 {
        slots.effects = [Some(admitted), None];
    } else {
        slots.effects[replace] = Some(admitted);
    }
    slots.marks[channel] = origin.serial;
    Ok(true)
}
fn validate_hostile(key: Key, origin: Origin, quote: Quote, divisor: u8) -> Result<usize, String> {
    key.validate()?;
    origin.validate()?;
    quote.validate()?;
    if !matches!(divisor, 1 | 2 | 4) {
        return Err("Invalid Bard resistance divisor".into());
    }
    let d = catalog::definition(quote.song);
    let slot = harm_slot(d.family).ok_or("Song requires its actual special consumer")?;
    Ok(slot)
}
fn apply_row(
    row: &mut Harmful,
    origin: Origin,
    quote: Quote,
    divisor: u8,
    slot: usize,
) -> Result<bool, String> {
    let d = catalog::definition(quote.song);
    let channel = channel(origin);
    if origin.serial <= row.marks[channel] {
        return Ok(false);
    }
    let mut incoming = Effect::new(origin, quote, divisor);
    if let Some(old) = row.effects[slot] {
        let old_d = catalog::definition(old.quote.song);
        if d.family == Family::Lullaby {
            return Ok(false);
        }
        let alternate = d.family == Family::Threnody && old.quote.song != quote.song;
        if !alternate
            && (((d.family == Family::Requiem || d.family == Family::Elegy) && d.tier < old_d.tier)
                || quote.power < old.power
                || (quote.power <= old.power
                    && incoming.remaining <= old.remaining
                    && d.tier <= old_d.tier))
        {
            return Ok(false);
        }
        incoming = old.refreshed(incoming);
    }
    row.effects[slot] = Some(incoming);
    row.marks[channel] = origin.serial;
    Ok(true)
}
fn advance_native(slots: &mut Slots, key: Option<Key>, out: &mut Vec<Pulse>) -> Result<(), String> {
    for effect in &mut slots.effects {
        if let Some(e) = effect {
            if e.advance() && catalog::definition(e.quote.song).family == Family::Paeon {
                out.push(Pulse::EnemyHeal {
                    key: key.ok_or("Bard native buff lost its life")?,
                    hp: e.power,
                    origin: e.origin,
                });
            }
            if e.remaining == 0 {
                *effect = None;
            }
        }
    }
    Ok(())
}
fn advance_harmful(
    row: &mut Harmful,
    eligible: [bool; 7],
    out: &mut Vec<Pulse>,
) -> Result<(), String> {
    for effect in &mut row.effects {
        if let Some(e) = effect {
            let active = match row.key.map(|key| key.target) {
                Some(Target::Friendly(r)) => friendly_index(r).is_none_or(|i| eligible[i]),
                _ => true,
            };
            if e.advance() && active && catalog::definition(e.quote.song).family == Family::Requiem
            {
                out.push(Pulse::Damage {
                    key: row.key.ok_or("Bard harmful effect lost its life")?,
                    amount: e.power,
                    origin: e.origin,
                });
            }
            if e.remaining == 0 {
                *effect = None;
            }
        }
    }
    Ok(())
}

fn friendly_index(r: Recipient) -> Option<usize> {
    match r {
        Recipient::Player => Some(0),
        Recipient::Companion(m) => Some(m as usize),
        _ => None,
    }
}
fn recipient(i: usize) -> Recipient {
    if i == 0 {
        Recipient::Player
    } else {
        Recipient::Companion(Member::decode(i as u8).expect("bounded Bard companion"))
    }
}
fn row_category(i: usize, target: Target) -> bool {
    match target {
        Target::Enemy(_) => i < 11,
        Target::Friendly(r @ (Recipient::Player | Recipient::Companion(_))) => {
            friendly_index(r).is_some_and(|n| i == 11 + n)
        }
        Target::Friendly(Recipient::PlayerPet { .. }) => i == 18,
        Target::Friendly(Recipient::HostilePet { .. }) => i == 19,
    }
}
fn channel(origin: Origin) -> usize {
    usize::from(matches!(origin.source, Source::Enemy(_)))
}
fn beneficial(target: TargetKind) -> bool {
    matches!(target, TargetKind::PartyArea | TargetKind::FriendlySingle)
}
fn harm_slot(family: Family) -> Option<usize> {
    match family {
        Family::Requiem => Some(0),
        Family::Lullaby => Some(1),
        Family::Elegy => Some(2),
        Family::Threnody => Some(3),
        _ => None,
    }
}
fn insertion_slot(slots: &Slots) -> usize {
    slots
        .effects
        .iter()
        .position(Option::is_none)
        .unwrap_or_else(|| {
            if slots.effects[0].unwrap().remaining <= slots.effects[1].unwrap().remaining {
                0
            } else {
                1
            }
        })
}
fn element_index(element: Element) -> usize {
    Element::ALL.iter().position(|e| *e == element).unwrap()
}
fn ailment_index(ailment: Ailment) -> usize {
    match ailment {
        Ailment::Sleep => 0,
        Ailment::Poison => 1,
        Ailment::Blind => 2,
        Ailment::Silence => 3,
        Ailment::Petrify => 4,
        Ailment::Curse => 5,
        Ailment::Bind => 6,
    }
}
fn attribute(song: u16) -> Option<usize> {
    match song {
        424 | 431 => Some(0),
        425 | 432 => Some(1),
        426 | 433 => Some(2),
        427 | 434 => Some(3),
        428 | 435 => Some(4),
        429 | 436 => Some(5),
        430 | 437 => Some(6),
        _ => None,
    }
}
fn project(slots: Slots) -> Modifiers {
    let mut out = Modifiers::default();
    for e in slots.effects.into_iter().flatten() {
        let d = catalog::definition(e.quote.song);
        let p = e.power;
        match d.family {
            Family::Minne => out.defense = out.defense.saturating_add(p),
            Family::Minuet => out.attack = out.attack.saturating_add(p),
            Family::Madrigal => out.accuracy = out.accuracy.saturating_add(p),
            Family::Prelude => out.ranged_accuracy = out.ranged_accuracy.saturating_add(p),
            Family::Mambo => out.evasion = out.evasion.saturating_add(p),
            Family::March => out.haste = u16::from(out.haste).saturating_add(p).min(43) as u8,
            Family::Mazurka => {
                out.move_percent = out.move_percent.max(p.min(u16::from(u8::MAX)) as u8)
            }
            Family::Etude => {
                if let Some(i) = attribute(e.quote.song.native()) {
                    out.attributes[i] =
                        out.attributes[i].saturating_add(p.min(i16::MAX as u16) as i16);
                }
            }
            Family::Carol => {
                if let Some(element) = d.affected_element {
                    let i = element_index(element);
                    out.resistance[i] = out.resistance[i].saturating_add(p);
                }
            }
            Family::AilmentResistance => {
                if let Some(ailment) = d.ailment {
                    let i = ailment_index(ailment);
                    out.ailment_chance[i] = (u16::from(out.ailment_chance[i]) + p).min(95) as u8;
                }
            }
            Family::Sirvente => {
                out.enmity_loss_reduction = (u16::from(out.enmity_loss_reduction) + p).min(50) as u8
            }
            Family::Dirge => {
                out.enmity_gain_reduction = (u16::from(out.enmity_gain_reduction) + p).min(50) as u8
            }
            Family::Hymnus => out.recovery = out.recovery.max(e.quote.recovery),
            _ => {}
        }
    }
    out
}
fn encode_effect(b: &mut [u8], effect: Option<Effect>) -> Result<(), String> {
    if let Some(e) = effect {
        b[..40].copy_from_slice(&e.origin.encode()?);
        b[40..104].copy_from_slice(&e.quote.encode()?);
        put32(b, 104, e.remaining);
        put16(b, 108, e.pulse);
        put16(b, 110, e.decay);
        put16(b, 112, e.power);
        b[114] = e.divisor;
        put16(b, 116, e.pulse_anchor);
        put16(b, 118, e.decay_anchor);
    }
    Ok(())
}
fn decode_effect(b: &[u8]) -> Result<Option<Effect>, String> {
    if b.iter().all(|v| *v == 0) {
        return Ok(None);
    }
    Ok(Some(Effect {
        origin: Origin::decode(&b[..40])?,
        quote: Quote::decode(&b[40..104])?,
        remaining: get32(b, 104),
        pulse: get16(b, 108),
        decay: get16(b, 110),
        power: get16(b, 112),
        divisor: b[114],
        pulse_anchor: get16(b, 116),
        decay_anchor: get16(b, 118),
    }))
}
fn encode_slots(b: &mut [u8], slots: Slots) -> Result<(), String> {
    put64(b, 0, slots.marks[0]);
    put64(b, 8, slots.marks[1]);
    for (i, e) in slots.effects.iter().enumerate() {
        encode_effect(&mut b[16 + i * EFFECT_SIZE..][..EFFECT_SIZE], *e)?;
    }
    Ok(())
}
fn decode_slots(b: &[u8]) -> Result<Slots, String> {
    Ok(Slots {
        marks: [get64(b, 0), get64(b, 8)],
        effects: [decode_effect(&b[16..144])?, decode_effect(&b[144..272])?],
    })
}
fn put16(b: &mut [u8], at: usize, n: u16) {
    b[at..at + 2].copy_from_slice(&n.to_le_bytes());
}
fn put32(b: &mut [u8], at: usize, n: u32) {
    b[at..at + 4].copy_from_slice(&n.to_le_bytes());
}
fn put64(b: &mut [u8], at: usize, n: u64) {
    b[at..at + 8].copy_from_slice(&n.to_le_bytes());
}
fn get16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(b[at..at + 2].try_into().unwrap())
}
fn get32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}
fn get64(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bard_catalog::SongId;
    use music::Capture;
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
    fn qc(id: u16, c: Capture) -> Quote {
        music::quote(SongId::new(id).unwrap(), c).unwrap()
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
    fn field() -> Field {
        let mut f = Field::default();
        f.adopt();
        f
    }
    fn player() -> BuffTarget {
        BuffTarget::Friendly(Recipient::Player)
    }
    #[test]
    fn percentile_draws_preserve_the_previous_percent_stream_and_cold_continue() {
        // Frozen pre-helper implementation, including zero chance's no-draw
        // branch. Compatibility requires both its outcomes and exact counter.
        fn previous_percent(draws: &mut u64, chance: u8) -> bool {
            if chance == 0 {
                return false;
            }
            let draw = *draws + 1;
            let mut n = draw.wrapping_add(0x9e3779b97f4a7c15);
            n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
            n ^= n >> 31;
            *draws = draw;
            n % 100 < u64::from(chance)
        }
        let mut f = field();
        let mut previous = field();
        for _ in 0..3 {
            for chance in 0..=100 {
                assert_eq!(
                    f.sample_percent(chance).unwrap(),
                    previous_percent(&mut previous.draws, chance)
                );
                assert_eq!(f.encode().unwrap(), previous.encode().unwrap());
            }
        }
        let bytes = f.encode().unwrap();
        let mut continued = Field::decode(&bytes).unwrap();
        for _ in 0..32 {
            let before = f;
            let percentile = f.sample_percentile().unwrap();
            assert!(percentile < 100);
            assert_eq!(continued.sample_percentile().unwrap(), percentile);
            assert_eq!(continued.encode().unwrap(), f.encode().unwrap());
            // Every old positive chance consumes that same single draw and
            // uses the identical threshold, even at chance100.
            for chance in 1..=100 {
                let mut branch = before;
                assert_eq!(branch.sample_percent(chance).unwrap(), percentile < chance);
                assert_eq!(branch.encode().unwrap(), f.encode().unwrap());
            }
        }
    }
    #[test]
    fn invalid_draws_and_hostile_claims_leave_exact_bytes_unchanged() {
        let mut cold = Field::default();
        let bytes = cold.encode().unwrap();
        assert!(cold.sample_percentile().is_err());
        assert!(cold.sample_percent(0).is_err());
        assert!(cold.sample_percent(101).is_err());
        let key = Key {
            target: Target::Enemy(100),
            scene: 3,
            population: 7,
            epoch: 1,
        };
        assert!(cold.hostile_release_fresh(key, origin(1)).is_err());
        assert!(cold.consume_hostile_release(key, origin(1)).is_err());
        assert_eq!(cold.encode().unwrap(), bytes);

        let mut f = field();
        let current = f.ensure_key(Target::Enemy(100), (3, 7)).unwrap();
        let missing = Key {
            target: Target::Enemy(200),
            ..current
        };
        let stale = Key {
            epoch: current.epoch + 1,
            ..current
        };
        let invalid = Key {
            scene: 0,
            ..current
        };
        let invalid_origin = enemy(invalid, 1);
        let bytes = f.encode().unwrap();
        for (key, release) in [
            (missing, origin(1)),
            (stale, origin(1)),
            (invalid, origin(1)),
            (current, origin(0)),
            (current, invalid_origin),
        ] {
            assert!(f.hostile_release_fresh(key, release).is_err());
            assert!(f.consume_hostile_release(key, release).is_err());
            assert_eq!(f.encode().unwrap(), bytes);
        }
        assert!(f.sample_percent(101).is_err());
        assert!(!f.sample_percent(0).unwrap());
        assert_eq!(f.encode().unwrap(), bytes);
        f.draws = u64::MAX;
        let bytes = f.encode().unwrap();
        assert!(f.sample_percentile().is_err());
        assert!(f.sample_percent(1).is_err());
        assert!(f.sample_percent(100).is_err());
        assert!(!f.sample_percent(0).unwrap());
        assert_eq!(f.encode().unwrap(), bytes);
    }
    #[test]
    fn effectless_hostile_claims_prevent_replay_without_changing_any_effect_slot() {
        let mut f = field();
        let key = f.ensure_key(Target::Enemy(100), (3, 7)).unwrap();
        let caster = f.ensure_key(Target::Enemy(200), (3, 7)).unwrap();
        let i = f.key_index(key).unwrap();
        let before = f;
        assert!(f.hostile_release_fresh(key, origin(20)).unwrap());
        assert_eq!(f, before);
        assert!(f.consume_hostile_release(key, origin(20)).unwrap());
        let mut expected = before;
        expected.harmful[i].marks[0] = 20;
        assert_eq!(f.encode().unwrap(), expected.encode().unwrap());
        for serial in [1, 19, 20] {
            let bytes = f.encode().unwrap();
            assert!(!f.hostile_release_fresh(key, origin(serial)).unwrap());
            assert!(!f.consume_hostile_release(key, origin(serial)).unwrap());
            assert!(!f.apply_hostile(key, origin(serial), q(368), 1).unwrap());
            assert_eq!(f.encode().unwrap(), bytes);
        }
        // Player and enemy channels keep their existing independent marks.
        assert!(f.hostile_release_fresh(key, enemy(caster, 1)).unwrap());
        assert!(f.consume_hostile_release(key, enemy(caster, 1)).unwrap());
        assert!(!f.hostile_release_fresh(key, enemy(caster, 1)).unwrap());
        assert_eq!(f.harmful[i].marks, [20, 1]);
        assert_eq!(f.harmful[i].effects, [None; 4]);
        let bytes = f.encode().unwrap();
        let continued = Field::decode(&bytes).unwrap();
        assert!(!continued.hostile_release_fresh(key, origin(20)).unwrap());
        assert!(continued.hostile_release_fresh(key, origin(21)).unwrap());
        assert_eq!(continued.encode().unwrap(), bytes);

        // Query order follows recipient rows and then family slots, regardless
        // of admission order. Origins remain exact, including the enemy source.
        assert!(f.apply_hostile(caster, origin(21), q(421), 1).unwrap());
        assert!(f.apply_hostile(key, enemy(caster, 2), q(421), 1).unwrap());
        assert!(f.apply_hostile(key, origin(21), q(368), 1).unwrap());
        let bytes = f.encode().unwrap();
        let expected = vec![
            (key, SongId::new(368).unwrap(), origin(21)),
            (key, SongId::new(421).unwrap(), enemy(caster, 2)),
            (caster, SongId::new(421).unwrap(), origin(21)),
        ];
        assert_eq!(f.harmful_effects().collect::<Vec<_>>(), expected);
        assert_eq!(
            f.harmful_songs().collect::<Vec<_>>(),
            expected
                .into_iter()
                .map(|(key, song, _)| (key, song))
                .collect::<Vec<_>>()
        );
        assert_eq!(f.encode().unwrap(), bytes);
    }
    #[test]
    fn hostile_claims_preserve_lasting_refusals_expiry_and_retired_life_rules() {
        let mut f = field();
        let key = f.ensure_key(Target::Enemy(100), (3, 7)).unwrap();
        assert!(f.apply_hostile(key, origin(1), q(376), 4).unwrap());
        assert!(!f.consume_hostile_release(key, origin(1)).unwrap());
        let i = f.key_index(key).unwrap();
        let effects = f.harmful[i].effects;
        // A rejected Lullaby refresh keeps its old semantics: apply alone
        // does not claim it. Its actual caller can consume that refused release.
        let before = f;
        assert!(!f.apply_hostile(key, origin(2), q(376), 4).unwrap());
        assert_eq!(f, before);
        assert!(f.hostile_release_fresh(key, origin(2)).unwrap());
        assert!(f.consume_hostile_release(key, origin(2)).unwrap());
        assert_eq!(f.harmful[i].effects, effects);
        assert!(!f.apply_hostile(key, origin(2), q(421), 1).unwrap());
        assert!(f.harmful_effect(key, 2).is_none());
        for _ in 0..q(376).duration / 4 {
            f.tick([true; 7]).unwrap();
        }
        assert_eq!(f.harmful[i].effects, [None; 4]);
        assert!(!f.hostile_release_fresh(key, origin(2)).unwrap());
        assert!(!f.consume_hostile_release(key, origin(1)).unwrap());
        assert!(!f.apply_hostile(key, origin(2), q(376), 1).unwrap());
        let mut continued = Field::decode(&f.encode().unwrap()).unwrap();
        assert!(!continued.hostile_release_fresh(key, origin(2)).unwrap());
        continued.retire(key);
        let retired = continued.encode().unwrap();
        assert!(continued.hostile_release_fresh(key, origin(3)).is_err());
        assert!(continued.consume_hostile_release(key, origin(3)).is_err());
        assert_eq!(continued.encode().unwrap(), retired);
        let new = continued.ensure_key(Target::Enemy(100), (3, 7)).unwrap();
        assert!(new.epoch > key.epoch);
        assert!(continued.hostile_release_fresh(new, origin(1)).unwrap());
        assert!(continued.consume_hostile_release(new, origin(1)).unwrap());
        assert!(continued.hostile_release_fresh(key, origin(3)).is_err());
        continued.validate().unwrap();
    }
    #[test]
    fn exact_id_lock_weaker_refresh_and_shortest_remaining_are_independent() {
        let mut f = field();
        let mut longer = capture();
        longer.instrument = Some(17344);
        assert!(f
            .apply_beneficial(player(), origin(1), qc(394, longer))
            .unwrap());
        assert!(f.apply_beneficial(player(), origin(2), q(389)).unwrap());
        let before = f;
        assert!(!f
            .apply_beneficial(player(), origin(3), qc(394, longer))
            .unwrap());
        assert_eq!(f, before);
        // Newer Minne has less remaining time than the older long Minuet.
        assert!(f.apply_beneficial(player(), origin(4), q(399)).unwrap());
        let m = f.modifiers(Recipient::Player);
        assert!(m.attack > 0 && m.accuracy > 0);
        assert_eq!(m.defense, 0);
        let exact = f.friendly[0]
            .effects
            .iter_mut()
            .flatten()
            .find(|e| e.quote.song.native() == 394)
            .unwrap();
        exact.remaining = 7100;
        let before = f;
        assert!(!f.apply_beneficial(player(), origin(5), q(394)).unwrap());
        assert_eq!(f, before);
        assert!(f
            .apply_beneficial(player(), origin(6), qc(394, longer))
            .unwrap());
        assert!(f.apply_beneficial(player(), origin(7), q(395)).unwrap());
        assert_eq!(
            f.modifiers(Recipient::Player).attack,
            qc(394, longer).power + q(395).power
        );
    }
    #[test]
    fn voice_collapse_and_mazurka_exclusion_happen_only_after_admission() {
        let mut f = field();
        f.apply_beneficial(player(), origin(1), q(389)).unwrap();
        f.apply_beneficial(player(), origin(2), q(394)).unwrap();
        let mut voice = capture();
        voice.instrument = None;
        voice.instrument_skill = 0;
        let before = f;
        assert!(!f
            .apply_beneficial(player(), origin(3), qc(389, voice))
            .unwrap());
        assert_eq!(f, before);
        assert!(f
            .apply_beneficial(player(), origin(4), qc(399, voice))
            .unwrap());
        assert_eq!(f.friendly[0].effects.iter().flatten().count(), 1);
        assert_eq!(f.modifiers(Recipient::Player).attack, 0);
        f.clear_friendly(Recipient::Player);
        assert!(f.apply_beneficial(player(), origin(5), q(467)).unwrap());
        assert!(f.apply_beneficial(player(), origin(6), q(465)).unwrap());
        assert_eq!(f.modifiers(Recipient::Player).move_percent, 25);
        let before = f;
        assert!(!f.apply_beneficial(player(), origin(7), q(467)).unwrap());
        assert_eq!(f, before);
        assert_eq!(f.friendly[0].effects.iter().flatten().count(), 1);
    }
    #[test]
    fn replay_survives_expiry_and_channels_allow_opposite_finish_order() {
        let mut f = field();
        f.apply_beneficial(player(), origin(10), q(386)).unwrap();
        let e = f.friendly[0].effects[0].as_mut().unwrap();
        e.remaining = 1;
        e.pulse = 1;
        assert!(matches!(
            f.tick([true; 7]).unwrap().as_slice(),
            [Pulse::Resources { mp: 1, .. }]
        ));
        let before = f;
        assert!(!f.apply_beneficial(player(), origin(10), q(386)).unwrap());
        assert_eq!(f, before);
        let key = f.ensure_key(Target::Enemy(100), (3, 7)).unwrap();
        let caster = f.ensure_key(Target::Enemy(200), (3, 7)).unwrap();
        assert!(f.apply_hostile(key, enemy(caster, 30), q(421), 1).unwrap());
        // Source channels release monotonically independently, not globally.
        assert!(f.apply_hostile(key, origin(20), q(368), 1).unwrap());
        let before = f;
        assert!(!f.apply_hostile(key, enemy(caster, 30), q(421), 1).unwrap());
        assert!(!f.apply_hostile(key, origin(19), q(369), 1).unwrap());
        assert_eq!(f, before);
    }
    #[test]
    fn hostile_families_are_independent_typed_and_do_not_fake_special_consumers() {
        let mut f = field();
        let key = f.ensure_key(Target::Enemy(100), (3, 7)).unwrap();
        f.apply_hostile(key, origin(1), q(369), 1).unwrap();
        f.apply_hostile(key, origin(2), q(421), 1).unwrap();
        f.apply_hostile(key, origin(3), q(454), 1).unwrap();
        f.apply_hostile(key, origin(4), q(463), 2).unwrap();
        assert_eq!(f.sleep(key), 900);
        assert_eq!(f.slow(key), q(421).power);
        assert_eq!(f.element_down(key, Element::Fire), q(454).power);
        let before = f;
        assert!(!f.apply_hostile(key, origin(5), q(368), 1).unwrap());
        assert!(!f.apply_hostile(key, origin(6), q(376), 1).unwrap());
        assert_eq!(f, before);
        assert!(f.apply_hostile(key, origin(7), q(422), 1).unwrap());
        f.tick([true; 7]).unwrap();
        assert!(f.apply_hostile(key, origin(8), q(422), 1).unwrap());
        assert!(!f.apply_hostile(key, origin(9), q(421), 1).unwrap());
        assert!(f.apply_hostile(key, origin(10), q(455), 4).unwrap());
        assert_eq!(f.element_down(key, Element::Fire), 0);
        assert_eq!(f.element_down(key, Element::Ice), q(455).power);
        f.wake(key);
        assert_eq!(f.sleep(key), 0);
        for song in [462, 464, 466] {
            let before = f;
            assert!(f.apply_hostile(key, origin(11), q(song), 1).is_err());
            assert_eq!(f, before);
        }
        let before = f;
        assert!(f.apply_hostile(key, origin(11), q(368), 3).is_err());
        assert_eq!(f, before);
    }
    #[test]
    fn pulses_decay_and_temporary_unplacement_never_bank_work() {
        let mut f = field();
        f.apply_beneficial(player(), origin(1), q(378)).unwrap();
        f.apply_beneficial(player(), origin(2), q(386)).unwrap();
        for _ in 0..180 {
            assert!(f.tick([false; 7]).unwrap().is_empty());
        }
        assert_eq!(f.friendly[0].effects.iter().flatten().count(), 2);
        for _ in 0..179 {
            assert!(f.tick([true; 7]).unwrap().is_empty());
        }
        let pulses = f.tick([true; 7]).unwrap();
        assert!(pulses
            .iter()
            .any(|p| matches!(p, Pulse::Resources { hp, mp: 0, .. } if *hp == q(378).power)));
        assert!(pulses
            .iter()
            .any(|p| matches!(p, Pulse::Resources { hp: 0, mp: 1, .. })));
        f.clear_friendly(Recipient::Player);
        let mut sv = capture();
        sv.soul_voice = true;
        f.apply_beneficial(player(), origin(3), qc(431, sv))
            .unwrap();
        let initial = f.modifiers(Recipient::Player).attributes[0];
        for _ in 0..600 {
            f.tick([true; 7]).unwrap();
        }
        assert_eq!(f.modifiers(Recipient::Player).attributes[0], initial - 2);
        let e = f.friendly[0].effects[0].as_mut().unwrap();
        e.power = e.quote.min_power;
        e.remaining = e.quote.duration - 6600;
        e.decay = 600;
        f.tick([true; 7]).unwrap();
        assert_eq!(f.modifiers(Recipient::Player).attributes[0], 2);
        let member = Recipient::Companion(Member::SanDoriaHealer);
        let body = f.ensure_key(Target::Friendly(member), (3, 7)).unwrap();
        f.apply_hostile(body, origin(4), q(368), 1).unwrap();
        let row = f.key_index(body).unwrap();
        let e = f.harmful[row].effects[0].as_mut().unwrap();
        e.pulse = 1;
        e.remaining -= 179;
        assert!(f.tick([false; 7]).unwrap().is_empty());
    }
    #[test]
    fn modifier_axes_are_named_and_native_paeon_has_a_real_typed_heal() {
        let mut f = field();
        for (song, axis) in [(389, 0), (394, 1), (399, 2), (401, 3), (403, 4), (419, 5)] {
            f.clear_friendly(Recipient::Player);
            f.apply_beneficial(player(), origin(1), q(song)).unwrap();
            let m = f.modifiers(Recipient::Player);
            assert_eq!(
                [
                    m.defense,
                    m.attack,
                    m.accuracy,
                    m.ranged_accuracy,
                    m.evasion,
                    u16::from(m.haste)
                ][axis],
                q(song).power
            );
        }
        f.clear_friendly(Recipient::Player);
        f.apply_beneficial(player(), origin(1), q(438)).unwrap();
        assert_eq!(f.modifiers(Recipient::Player).resistance[0], q(438).power);
        f.clear_friendly(Recipient::Player);
        f.apply_beneficial(player(), origin(1), q(415)).unwrap();
        assert_eq!(
            f.modifiers(Recipient::Player).ailment_chance[6],
            q(415).power as u8
        );
        f.clear_friendly(Recipient::Player);
        let mut c = capture();
        c.ranks[7] = 5;
        c.ranks[8] = 5;
        f.apply_beneficial(player(), origin(1), qc(468, c)).unwrap();
        f.apply_beneficial(player(), origin(2), qc(469, c)).unwrap();
        let m = f.modifiers(Recipient::Player);
        assert_eq!(m.enmity_loss_reduction, 50);
        assert_eq!(m.enmity_gain_reduction, 50);
        let key = f.ensure_key(Target::Enemy(100), (3, 7)).unwrap();
        f.apply_beneficial(BuffTarget::Enemy(key), enemy(key, 3), q(378))
            .unwrap();
        let e = f.native[0].effects[0].as_mut().unwrap();
        e.pulse = 1;
        e.remaining -= 179;
        assert!(f.tick([true; 7]).unwrap().iter().any(
            |p| matches!(p, Pulse::EnemyHeal { key: k, hp, .. } if *k == key && *hp == q(378).power)
        ));
        let before = f;
        assert!(f
            .apply_beneficial(BuffTarget::Enemy(key), enemy(key, 4), q(464))
            .is_err());
        assert_eq!(f, before);
        assert!(f
            .apply_beneficial(
                BuffTarget::Friendly(Recipient::PlayerPet { generation: 1 }),
                origin(5),
                q(389)
            )
            .is_err());
    }
    #[test]
    fn generation_capacity_transfer_and_retirement_are_atomic() {
        let mut f = field();
        let old = f.ensure_key(Target::Enemy(1), (3, 7)).unwrap();
        for actor in 2..=11 {
            f.ensure_key(Target::Enemy(actor), (3, 7)).unwrap();
        }
        let before = f;
        assert!(f.ensure_key(Target::Enemy(12), (3, 7)).is_err());
        assert_eq!(f, before);
        assert!(f.ensure_key(Target::Enemy(1), (4, 7)).is_err());
        assert_eq!(f, before);
        let pet = f
            .ensure_key(
                Target::Friendly(Recipient::PlayerPet { generation: 1 }),
                (3, 7),
            )
            .unwrap();
        assert_eq!((pet.scene, pet.population), (0, 0));
        let before = f;
        assert!(f
            .ensure_key(
                Target::Friendly(Recipient::PlayerPet { generation: 2 }),
                (3, 7)
            )
            .is_err());
        assert_eq!(f, before);
        f.apply_hostile(old, origin(1), q(368), 1).unwrap();
        f.tick([true; 7]).unwrap();
        let old_i = f.key_index(old).unwrap();
        let payload = f.harmful[old_i].effects;
        f.move_debuffs(old, pet).unwrap();
        assert_eq!(f.harmful[18].effects, payload);
        assert_eq!(f.harmful[old_i].effects, [None; 4]);
        f.apply_hostile(old, origin(2), q(421), 1).unwrap();
        let before = f;
        assert!(f.move_debuffs(old, pet).is_err());
        assert_eq!(f, before);
        f.retire(old);
        assert_eq!(f.slow(old), 0);
        let new = f.ensure_key(Target::Enemy(1), (3, 7)).unwrap();
        assert!(new.epoch > pet.epoch);
        assert_ne!(new, old);
        assert_eq!(f.harmful_effect(pet, 0).unwrap().pulse, 179);
    }
    #[test]
    fn ko_recovery_is_provenance_bound_single_use_and_survives_retire() {
        let mut f = field();
        let body = f
            .ensure_key(Target::Friendly(Recipient::Player), (3, 7))
            .unwrap();
        let mut c = capture();
        c.soul_voice = true;
        f.apply_beneficial(player(), origin(7), qc(464, c)).unwrap();
        f.on_friendly_ko(Recipient::Player);
        assert_eq!(f.modifiers(Recipient::Player), Modifiers::default());
        f.on_friendly_ko(Recipient::Player);
        f.retire(body);
        assert_eq!(
            f.recovery(Recipient::Player),
            Some(Recovery {
                origin: origin(7),
                grade: 2
            })
        );
        let bytes = f.encode().unwrap();
        let mut restored = Field::decode(&bytes).unwrap();
        assert_eq!(restored.take_recovery(Recipient::Player).unwrap().grade, 2);
        assert!(restored.take_recovery(Recipient::Player).is_none());
        assert!(restored.recovery(Recipient::Player).is_none());
        f.clear_friendly(Recipient::Player);
        assert!(f.recovery(Recipient::Player).is_none());
    }
    #[test]
    fn character_merge_preserves_world_and_monotonic_draws_without_rewinding() {
        let mut world = field();
        let native = world.ensure_key(Target::Enemy(100), (3, 7)).unwrap();
        let hostile = world
            .ensure_key(
                Target::Friendly(Recipient::HostilePet {
                    owner: 100,
                    generation: 1,
                }),
                (3, 7),
            )
            .unwrap();
        world.apply_hostile(native, origin(1), q(368), 1).unwrap();
        world.apply_hostile(hostile, origin(2), q(421), 1).unwrap();
        for _ in 0..5 {
            world.sample_percent(50).unwrap();
        }
        let mut character = field();
        let pet = character
            .ensure_key(
                Target::Friendly(Recipient::PlayerPet { generation: 8 }),
                (4, 9),
            )
            .unwrap();
        character.apply_hostile(pet, origin(3), q(454), 1).unwrap();
        character
            .apply_beneficial(player(), origin(4), q(394))
            .unwrap();
        let mut joined = world.with_character_from(&character);
        joined.validate().unwrap();
        assert_eq!(joined.slow(hostile), q(421).power);
        assert_eq!(joined.element_down(pet, Element::Fire), q(454).power);
        assert!(joined.harmful_effect(native, 0).is_some());
        assert_eq!(joined.modifiers(Recipient::Player).attack, q(394).power);
        assert_eq!(joined.draws, 5);
        assert_eq!(
            joined.sample_percent(50).unwrap(),
            world.sample_percent(50).unwrap()
        );
        let before = joined;
        assert!(!joined.sample_percent(0).unwrap());
        assert_eq!(joined, before);
        assert!(joined.sample_percent(101).is_err());
        assert_eq!(joined, before);
        joined.draws = u64::MAX;
        let before = joined;
        assert!(joined.sample_percent(100).is_err());
        assert_eq!(joined, before);
    }
    #[test]
    fn codec_is_exact_canonical_and_keeps_relative_phases() {
        validate_definition().unwrap();
        assert_eq!(Field::default().encode().unwrap(), [0; RECORD_SIZE]);
        assert_eq!(Field::decode(&[0; RECORD_SIZE]).unwrap(), Field::default());
        let mut f = field();
        let key = f.ensure_key(Target::Enemy(100), (3, 7)).unwrap();
        f.apply_hostile(key, origin(1), q(368), 2).unwrap();
        f.apply_beneficial(player(), origin(2), q(386)).unwrap();
        for _ in 0..17 {
            f.tick([true; 7]).unwrap();
        }
        f.sample_percent(50).unwrap();
        let bytes = f.encode().unwrap();
        let mut restored = Field::decode(&bytes).unwrap();
        assert_eq!(restored, f);
        for _ in 0..200 {
            assert_eq!(
                restored.tick([true; 7]).unwrap(),
                f.tick([true; 7]).unwrap()
            );
        }
        assert_eq!(restored, f);
        for at in [
            0,
            8,
            10,
            11,
            16,
            40,
            FRIENDLY_AT + 16 + 127,
            HARMFUL_AT + 47,
            RECOVERY_AT + 47,
            USED_SIZE,
            RECORD_SIZE - 1,
        ] {
            let mut bad = bytes;
            bad[at] ^= 128;
            assert!(Field::decode(&bad).is_err(), "accepted mutation at{at}");
        }
        assert!(Field::decode(&bytes[..RECORD_SIZE - 1]).is_err());
    }
    #[test]
    fn elapsed_proof_refuses_early_pulse_and_boosted_etude_after_refresh() {
        let mut f = field();
        f.apply_beneficial(player(), origin(1), q(386)).unwrap();
        f.apply_beneficial(player(), origin(2), q(431)).unwrap();
        for _ in 0..601 {
            f.tick([true; 7]).unwrap();
        }
        // Both spells can now refresh under the old120-second beneficial rule.
        let pulse_before = f.friendly[0].effects[0].unwrap().pulse;
        let decay_before = f.friendly[0].effects[1].unwrap().decay;
        assert!(f.apply_beneficial(player(), origin(3), q(386)).unwrap());
        assert!(f.apply_beneficial(player(), origin(4), q(431)).unwrap());
        assert_eq!(f.friendly[0].effects[0].unwrap().pulse_anchor, pulse_before);
        assert_eq!(f.friendly[0].effects[1].unwrap().decay_anchor, decay_before);
        assert_eq!(
            f.modifiers(Recipient::Player).attributes[0],
            q(431).power as i16
        );
        f.tick([true; 7]).unwrap();
        let bytes = f.encode().unwrap();
        let mut early = bytes;
        let at = FRIENDLY_AT + 16 + 108;
        put16(&mut early, at, 1);
        assert!(Field::decode(&early).is_err());
        for _ in 0..600 {
            f.tick([true; 7]).unwrap();
        }
        let mut boosted = f.encode().unwrap();
        let at = FRIENDLY_AT + 16 + EFFECT_SIZE + 112;
        put16(&mut boosted, at, q(431).power);
        assert!(Field::decode(&boosted).is_err());
    }
}
