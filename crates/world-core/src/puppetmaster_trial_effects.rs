//! Pure independent-trial effects; no method delivers HP damage or retaliation.
//!
//! PTE1 is fixed256: magic0..4, revision4, active5, zero6..8,
//! identity8..16, attempt number16..20, owner20..24, scene24..32,
//! population32..40, implicit Player PFD epoch40..48, Valkeng generation48..52,
//! zero52..64, six remaining clocks64..76, six elapsed phases76..88,
//! Lightning spikes remaining88..90/power90..92, zero92..256.
//! Binding persists through terminal-inside outcomes; clear_effects removes
//! effects there, and the parent clears the full field on checked exit.
//! Each new elemental application starts a saved elapsed180 phase. Unlike frozen
//! PFX1 remaining-modulo timing (a quarter-duration effect first pulses at90),
//! this explicit authored policy first pulses at180 for every resistance tier.
//! PFX1 and its previous partial initial timing remain unchanged.
use crate::{
    attributes::Attribute,
    pets::{Recipient, Target},
    physical::Fighter,
    puppetmaster_feedback::Key,
    puppetmaster_trial::progress::Attempt,
    spellbook::Spell,
};

pub const RECORD_SIZE: usize = 256;
pub const ELEMENTAL_DURATION: u16 = 5400;
pub const ELEMENTAL_PERIOD: u16 = 180;
pub const ELEMENTAL_DAMAGE: u16 = 5;
pub const ATTRIBUTE_PENALTY: u16 = 5;
pub const FROST_ACCURACY: u16 = 10;
pub const CHOKE_EVASION: u16 = 10;
pub const RASP_DEFENSE: u16 = 15;
pub const DROWN_ATTACK: u16 = 15;
pub const WEAKNESS_THRESHOLD: i16 = 5;
pub const SPIKES_DURATION: u16 = 18000;
pub const SPIKES_POWER: u16 = 12;
pub const ELEMENTALS: [Spell; 6] = [
    Spell::Burn,
    Spell::Frost,
    Spell::Choke,
    Spell::Rasp,
    Spell::Shock,
    Spell::Drown,
];
const ATTRIBUTES: [Attribute; 6] = [
    Attribute::Intelligence,
    Attribute::Dexterity,
    Attribute::Agility,
    Attribute::Vitality,
    Attribute::Mind,
    Attribute::Strength,
];
const MAGIC: &[u8; 4] = b"PTE1";
const REVISION: u8 = 1;
const POLICY: &[u8] = b"PTE1:rev1:fixed256:active5:identity8:attemptNumber16:owner20:scene24:population32:implicitPlayerEpoch40:ValkengGeneration48:zero52..64:remaining6u16at64:elapsed6u16at76:spikesRemaining88:spikesPower90:zero92..256:opposed-cycle-winning-clears-next-suppressor-previous:divisors1-2-4:period-per-effect-elapsed:stats-before-fighter-derived-modifiers-only:threshold-positive-accuracy:elapsed-compatible-with-initial5400-2700-1350:first-pulse180-unlike-frozen-PFX-quarter90:trial-binding-kept-terminal-inside:clear-effects-terminal:clear-field-exit:no-damage-delivery:no-RNG:no-PET-PFX-PTK-reinterpretation";

pub fn identity() -> u64 {
    let mut bytes = POLICY.to_vec();
    for n in [
        RECORD_SIZE as u64,
        u64::from(REVISION),
        u64::from(ELEMENTAL_DURATION),
        u64::from(ELEMENTAL_PERIOD),
        u64::from(ELEMENTAL_DAMAGE),
        u64::from(ATTRIBUTE_PENALTY),
        u64::from(FROST_ACCURACY),
        u64::from(CHOKE_EVASION),
        u64::from(RASP_DEFENSE),
        u64::from(DROWN_ATTACK),
        WEAKNESS_THRESHOLD as u64,
        u64::from(SPIKES_DURATION),
        u64::from(SPIKES_POWER),
        crate::puppetmaster_trial::ARENA_SCENE,
        u64::from(crate::puppetmaster_trial::MENTOR_ACTOR),
    ] {
        bytes.extend(n.to_le_bytes());
    }
    for (spell, attribute) in ELEMENTALS.into_iter().zip(ATTRIBUTES) {
        bytes.extend((spell as u16).to_le_bytes());
        bytes.push(attribute as u8);
    }
    crate::area::fingerprint(&bytes)
}
pub fn validate_definition() -> Result<(), String> {
    if crate::complete_magic::duration(Spell::ShockSpikes) != u32::from(SPIKES_DURATION)
        || crate::complete_magic::strength(Spell::ShockSpikes, 75) != SPIKES_POWER
        || ELEMENTALS
            .iter()
            .any(|s| crate::complete_magic::duration(*s) != u32::from(ELEMENTAL_DURATION))
    {
        return Err(
            "Independent PUP effect policy differs from its existing authored spell rules".into(),
        );
    }
    Field::default().validate()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Binding {
    attempt: Attempt,
    player_key: Key,
    valkeng_generation: u32,
}
impl Binding {
    fn validate(self) -> Result<(), String> {
        self.attempt.validate()?;
        self.player_key.validate()?;
        if self.player_key.target != Target::Friendly(Recipient::Player)
            || self.valkeng_generation == 0
        {
            return Err(
                "Independent PUP effects require exact Player and Valkeng lifetimes".into(),
            );
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Elemental {
    remaining: u16,
    elapsed: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spikes {
    pub remaining: u16,
    pub power: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    binding: Option<Binding>,
    elementals: [Elemental; 6],
    spikes: Spikes,
}
impl Field {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn attempt(self) -> Option<Attempt> {
        self.binding.map(|b| b.attempt)
    }
    pub fn player_key(self) -> Option<Key> {
        self.binding.map(|b| b.player_key)
    }
    pub fn valkeng_generation(self) -> Option<u32> {
        self.binding.map(|b| b.valkeng_generation)
    }
    /// Parent stages this with actual PPQ/PPI/PET admission. No actor, resource,
    /// policy adoption or effects are created, and an existing binding is retained.
    pub fn bind_attempt(
        &mut self,
        attempt: Attempt,
        player_key: Key,
        valkeng_generation: u32,
    ) -> Result<bool, String> {
        self.validate()?;
        let binding = Binding {
            attempt,
            player_key,
            valkeng_generation,
        };
        binding.validate()?;
        if self.used() {
            return Ok(false);
        }
        self.binding = Some(binding);
        Ok(true)
    }
    pub fn clear_effects(&mut self) -> bool {
        let changed =
            self.elementals != [Elemental::default(); 6] || self.spikes != Spikes::default();
        self.elementals = [Elemental::default(); 6];
        self.spikes = Spikes::default();
        changed
    }
    /// Only an already authenticated current player lifetime may be affected.
    /// A winning element replaces the next element; its suppressor rejects it.
    pub fn apply_player_elemental(&mut self, key: Key, spell: Spell, divisor: u16) -> bool {
        let Some(i) = ELEMENTALS.iter().position(|s| *s == spell) else {
            return false;
        };
        if self.player_key() != Some(key)
            || !matches!(divisor, 1 | 2 | 4)
            || self.elementals[(i + 5) % 6].remaining > 0
        {
            return false;
        }
        self.elementals[(i + 1) % 6] = Elemental::default();
        self.elementals[i] = Elemental {
            remaining: ELEMENTAL_DURATION / divisor,
            elapsed: 0,
        };
        true
    }
    pub fn has(self, spell: Spell) -> bool {
        self.remaining(spell) > 0
    }
    pub fn remaining(self, spell: Spell) -> u16 {
        ELEMENTALS
            .iter()
            .position(|s| *s == spell)
            .map_or(0, |i| self.elementals[i].remaining)
    }
    pub fn player_attribute_penalty(self, attribute: Attribute) -> u16 {
        ATTRIBUTES
            .iter()
            .position(|a| *a == attribute)
            .filter(|i| self.elementals[*i].remaining > 0)
            .map_or(0, |_| ATTRIBUTE_PENALTY)
    }
    /// Attributes must already be reduced once by player_attribute_penalty before
    /// fighter construction; this hook applies only the additional derived terms.
    pub fn apply_player_fighter_modifiers(self, fighter: &mut Fighter) {
        if self.has(Spell::Frost) {
            fighter.accuracy = fighter.accuracy.saturating_sub(FROST_ACCURACY);
        }
        if self.has(Spell::Choke) {
            fighter.evasion = fighter.evasion.saturating_sub(CHOKE_EVASION);
        }
        if self.has(Spell::Rasp) {
            fighter.defense = fighter.defense.saturating_sub(RASP_DEFENSE);
        }
        if self.has(Spell::Drown) {
            fighter.attack = fighter.attack.saturating_sub(DROWN_ATTACK);
        }
    }
    /// Positive accuracy-threshold adjustment, matching PFX1. The complete-magic
    /// resistance-sign API uses the negative of this value.
    pub fn resistance_adjustment(self, spell: Spell) -> i16 {
        (if self.has(Spell::Shock) {
            WEAKNESS_THRESHOLD
        } else {
            0
        }) + if self.has(Spell::Burn) && spell.elemental_attack() {
            WEAKNESS_THRESHOLD
        } else {
            0
        }
    }
    /// Pure requested periodic HP damage. The parent must settle actual HP,
    /// defeat and interruption. Pausing means not calling tick, and never grants TP.
    pub fn tick(&mut self) -> u16 {
        let mut damage = 0;
        for effect in &mut self.elementals {
            if effect.remaining == 0 {
                continue;
            }
            effect.remaining -= 1;
            effect.elapsed += 1;
            if effect.elapsed == ELEMENTAL_PERIOD {
                effect.elapsed = 0;
                damage += ELEMENTAL_DAMAGE;
            }
            if effect.remaining == 0 {
                *effect = Elemental::default();
            }
        }
        self.spikes.remaining = self.spikes.remaining.saturating_sub(1);
        if self.spikes.remaining == 0 {
            self.spikes = Spikes::default();
        }
        damage
    }
    /// Actual MP payment, cast impact, coexistence, attacker/proc/Stun and damage
    /// delivery are obligations of the later authoritative runtime adapter.
    pub fn apply_spikes(&mut self, generation: u32) -> bool {
        if self.valkeng_generation() != Some(generation) {
            return false;
        }
        self.spikes = Spikes {
            remaining: SPIKES_DURATION,
            power: SPIKES_POWER,
        };
        true
    }
    pub fn spikes(self, generation: u32) -> Option<Spikes> {
        (self.valkeng_generation() == Some(generation) && self.spikes.remaining > 0)
            .then_some(self.spikes)
    }
    /// Different/absent attempt clears the full field. A terminal-inside attempt
    /// retains its original binding with no effects. Lifetime replacement only
    /// clears the affected effects; it never rebinds or transfers them.
    pub fn reconcile(
        &mut self,
        attempt: Option<Attempt>,
        player_key: Option<Key>,
        valkeng_generation: Option<u32>,
        running: bool,
    ) {
        if self.attempt() != attempt {
            *self = Self::default();
        } else if !running {
            self.clear_effects();
        } else {
            if self.player_key() != player_key {
                self.elementals = [Elemental::default(); 6];
            }
            if self.valkeng_generation() != valkeng_generation {
                self.spikes = Spikes::default();
            }
        }
    }
    pub fn validate(self) -> Result<(), String> {
        let Some(binding) = self.binding else {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Unbound independent PUP effects contain state".into())
            };
        };
        binding.validate()?;
        for (i, effect) in self.elementals.into_iter().enumerate() {
            if effect.remaining > ELEMENTAL_DURATION
                || effect.elapsed >= ELEMENTAL_PERIOD
                || effect.remaining == 0 && effect != Elemental::default()
                || effect.remaining > 0
                    && (![1, 2, 4].into_iter().any(|divisor| {
                        let initial = ELEMENTAL_DURATION / divisor;
                        effect.remaining <= initial
                            && (initial - effect.remaining) % ELEMENTAL_PERIOD == effect.elapsed
                    }) || self.elementals[(i + 1) % 6].remaining > 0)
            {
                return Err("Independent PUP elemental clock/opposition differs".into());
            }
        }
        if self.spikes.remaining > SPIKES_DURATION
            || self.spikes.remaining == 0 && self.spikes.power != 0
            || self.spikes.remaining > 0 && self.spikes.power != SPIKES_POWER
        {
            return Err("Independent PUP Lightning spikes clock/power differs".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut bytes = [0; RECORD_SIZE];
        let Some(binding) = self.binding else {
            return Ok(bytes);
        };
        bytes[..4].copy_from_slice(MAGIC);
        bytes[4] = REVISION;
        bytes[5] = 1;
        bytes[8..16].copy_from_slice(&identity().to_le_bytes());
        bytes[16..20].copy_from_slice(&binding.attempt.number.to_le_bytes());
        bytes[20..24].copy_from_slice(&binding.attempt.owner.to_le_bytes());
        bytes[24..32].copy_from_slice(&binding.attempt.scene.to_le_bytes());
        bytes[32..40].copy_from_slice(&binding.attempt.population.to_le_bytes());
        bytes[40..48].copy_from_slice(&binding.player_key.epoch.to_le_bytes());
        bytes[48..52].copy_from_slice(&binding.valkeng_generation.to_le_bytes());
        for (i, effect) in self.elementals.into_iter().enumerate() {
            bytes[64 + i * 2..66 + i * 2].copy_from_slice(&effect.remaining.to_le_bytes());
            bytes[76 + i * 2..78 + i * 2].copy_from_slice(&effect.elapsed.to_le_bytes());
        }
        bytes[88..90].copy_from_slice(&self.spikes.remaining.to_le_bytes());
        bytes[90..92].copy_from_slice(&self.spikes.power.to_le_bytes());
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Independent PUP effects extent differs".into());
        }
        if bytes.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        validate_definition()?;
        if &bytes[..4] != MAGIC
            || bytes[4] != REVISION
            || bytes[5] != 1
            || bytes[8..16] != identity().to_le_bytes()
        {
            return Err("Independent PUP effects revision/identity differs".into());
        }
        let u16at = |i| u16::from_le_bytes(bytes[i..i + 2].try_into().unwrap());
        let u32at = |i| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
        let u64at = |i| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
        let binding = Binding {
            attempt: Attempt {
                number: u32at(16),
                owner: u32at(20),
                scene: u64at(24),
                population: u64at(32),
            },
            player_key: Key {
                target: Target::Friendly(Recipient::Player),
                epoch: u64at(40),
            },
            valkeng_generation: u32at(48),
        };
        let mut field = Self {
            binding: Some(binding),
            spikes: Spikes {
                remaining: u16at(88),
                power: u16at(90),
            },
            ..Self::default()
        };
        for (i, effect) in field.elementals.iter_mut().enumerate() {
            *effect = Elemental {
                remaining: u16at(64 + i * 2),
                elapsed: u16at(76 + i * 2),
            };
        }
        field.validate()?;
        if field.encode()?.as_slice() != bytes {
            return Err("Noncanonical independent PUP effects reserved bytes".into());
        }
        Ok(field)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn attempt() -> Attempt {
        Attempt {
            number: 1,
            scene: crate::puppetmaster_trial::ARENA_SCENE,
            population: 7,
            owner: crate::puppetmaster_trial::MENTOR_ACTOR,
        }
    }
    fn player_key() -> Key {
        Key {
            target: Target::Friendly(Recipient::Player),
            epoch: 9,
        }
    }
    fn field() -> Field {
        let mut field = Field::default();
        assert!(field.bind_attempt(attempt(), player_key(), 3).unwrap());
        field
    }
    #[test]
    fn puppetmaster_trial_effects_binding_is_exact_atomic_and_grants_no_effects() {
        validate_definition().unwrap();
        assert_eq!(Field::default().encode().unwrap(), [0; RECORD_SIZE]);
        assert_eq!(Field::decode(&[0; RECORD_SIZE]).unwrap(), Field::default());
        let mut empty = Field::default();
        for (stamp, key, generation) in [
            (
                Attempt {
                    number: 0,
                    ..attempt()
                },
                player_key(),
                3,
            ),
            (
                Attempt {
                    scene: 1,
                    ..attempt()
                },
                player_key(),
                3,
            ),
            (
                Attempt {
                    owner: 1,
                    ..attempt()
                },
                player_key(),
                3,
            ),
            (
                Attempt {
                    population: 0,
                    ..attempt()
                },
                player_key(),
                3,
            ),
            (
                attempt(),
                Key {
                    epoch: 0,
                    ..player_key()
                },
                3,
            ),
            (
                attempt(),
                Key {
                    target: Target::Enemy(100),
                    ..player_key()
                },
                3,
            ),
            (attempt(), player_key(), 0),
        ] {
            assert!(empty.bind_attempt(stamp, key, generation).is_err());
            assert_eq!(empty, Field::default());
        }
        let mut f = field();
        let bound = f;
        assert!(!f.bind_attempt(attempt(), player_key(), 4).unwrap());
        assert_eq!(f, bound);
        assert_eq!(f.attempt(), Some(attempt()));
        assert_eq!(f.player_key(), Some(player_key()));
        assert_eq!(f.valkeng_generation(), Some(3));
        assert!(ELEMENTALS.into_iter().all(|s| !f.has(s)));
        assert_eq!(f.spikes(3), None);
        assert!(!f.clear_effects());
        assert_eq!(Field::decode(&f.encode().unwrap()).unwrap(), f);
    }
    #[test]
    fn puppetmaster_trial_effects_opposition_and_partial_rules_match_authored_policy() {
        let mut f = field();
        for (i, spell) in ELEMENTALS.into_iter().enumerate() {
            f.clear_effects();
            assert!(f.apply_player_elemental(player_key(), spell, 2));
            assert_eq!(f.remaining(spell), 2700);
            let before = f;
            assert!(!f.apply_player_elemental(player_key(), ELEMENTALS[(i + 1) % 6], 1));
            assert_eq!(f, before);
            assert!(f.apply_player_elemental(player_key(), ELEMENTALS[(i + 5) % 6], 4));
            assert!(!f.has(spell));
            assert_eq!(f.remaining(ELEMENTALS[(i + 5) % 6]), 1350);
            f.validate().unwrap();
        }
        let before = f;
        for (key, spell, divisor) in [
            (player_key(), Spell::Burn, 0),
            (player_key(), Spell::Burn, 3),
            (player_key(), Spell::Thunder, 1),
            (
                Key {
                    epoch: 10,
                    ..player_key()
                },
                Spell::Burn,
                1,
            ),
        ] {
            assert!(!f.apply_player_elemental(key, spell, divisor));
            assert_eq!(f, before);
        }
        assert!(!Field::default().apply_player_elemental(player_key(), Spell::Burn, 1));
    }
    #[test]
    fn puppetmaster_trial_effects_attributes_derived_terms_and_resistance_are_separate() {
        let mut f = field();
        for (spell, attribute) in ELEMENTALS.into_iter().zip(ATTRIBUTES) {
            f.clear_effects();
            assert!(f.apply_player_elemental(player_key(), spell, 1));
            for other in Attribute::ALL {
                assert_eq!(
                    f.player_attribute_penalty(other),
                    if other == attribute { 5 } else { 0 }
                );
            }
        }
        f.clear_effects();
        let stats = crate::attributes::Values([20; 7]);
        let base = Fighter {
            level: 70,
            stats,
            damage: 10,
            rank: 1,
            attack: 100,
            defense: 100,
            accuracy: 100,
            evasion: 100,
            staff: false,
            critical: false,
            critical_bonus: 0,
            critical_evasion: 0,
            critical_damage: 0,
            critical_defense: 0,
            damage_limit: 0,
            immune: false,
        };
        assert!(f.apply_player_elemental(player_key(), Spell::Frost, 1));
        assert!(f.apply_player_elemental(player_key(), Spell::Rasp, 1));
        assert!(f.apply_player_elemental(player_key(), Spell::Drown, 1));
        let mut affected = base;
        f.apply_player_fighter_modifiers(&mut affected);
        assert_eq!(
            (
                affected.attack,
                affected.defense,
                affected.accuracy,
                affected.evasion
            ),
            (85, 85, 90, 100)
        );
        assert_eq!(
            affected.stats, stats,
            "caller reduces attributes before fighter construction exactly once"
        );
        f.clear_effects();
        assert!(f.apply_player_elemental(player_key(), Spell::Burn, 1));
        assert!(f.apply_player_elemental(player_key(), Spell::Shock, 1));
        assert_eq!(f.resistance_adjustment(Spell::Fire), 10);
        assert_eq!(f.resistance_adjustment(Spell::Slow), 5);
    }
    #[test]
    fn puppetmaster_trial_effects_exact_independent_pulses_survive_two_continues() {
        let mut f = field();
        assert!(f.apply_player_elemental(player_key(), Spell::Burn, 4));
        for _ in 0..100 {
            assert_eq!(f.tick(), 0);
        }
        assert!(f.apply_player_elemental(player_key(), Spell::Choke, 1));
        let mut resumed = Field::decode(&f.encode().unwrap()).unwrap();
        let mut damage = 0;
        for tick in 1..=80 {
            let actual = f.tick();
            assert_eq!(resumed.tick(), actual);
            assert_eq!(actual, if tick == 80 { 5 } else { 0 });
            damage += actual;
        }
        let mut resumed_twice = Field::decode(&resumed.encode().unwrap()).unwrap();
        for _ in 0..1170 {
            let actual = f.tick();
            assert_eq!(resumed.tick(), actual);
            assert_eq!(resumed_twice.tick(), actual);
            damage += actual;
        }
        assert!(!f.has(Spell::Burn));
        assert_eq!(f.remaining(Spell::Choke), 4150);
        assert_eq!(damage, 35 + 30);
        assert_eq!((resumed, resumed_twice), (f, f));
        f.validate().unwrap();
    }
    #[test]
    fn puppetmaster_trial_effects_spikes_are_finite_generation_bound_and_have_no_damage_receipt() {
        let mut f = field();
        assert!(!f.apply_spikes(0));
        assert!(!f.apply_spikes(4));
        assert!(f.apply_spikes(3));
        assert_eq!(
            f.spikes(3),
            Some(Spikes {
                remaining: SPIKES_DURATION,
                power: SPIKES_POWER
            })
        );
        assert_eq!(f.spikes(4), None);
        let mut restored = Field::decode(&f.encode().unwrap()).unwrap();
        for _ in 0..SPIKES_DURATION - 1 {
            assert_eq!(restored.tick(), 0);
        }
        assert_eq!(restored.spikes(3).unwrap().remaining, 1);
        assert_eq!(restored.tick(), 0);
        assert_eq!(restored.spikes(3), None);
        assert_eq!(restored, field());
    }
    #[test]
    fn puppetmaster_trial_effects_terminal_and_lifetime_cleanup_never_rebinds() {
        let mut f = field();
        assert!(f.apply_spikes(3));
        assert!(f.apply_player_elemental(player_key(), Spell::Burn, 1));
        let bound = f.binding;
        f.reconcile(
            Some(attempt()),
            Some(Key {
                epoch: 10,
                ..player_key()
            }),
            Some(3),
            true,
        );
        assert!(!f.has(Spell::Burn));
        assert!(f.spikes(3).is_some());
        assert_eq!(f.binding, bound);
        assert!(f.apply_player_elemental(player_key(), Spell::Burn, 1));
        f.reconcile(Some(attempt()), Some(player_key()), Some(4), true);
        assert!(f.has(Spell::Burn));
        assert_eq!(f.spikes(3), None);
        assert_eq!(f.binding, bound);
        assert!(f.apply_spikes(3));
        f.reconcile(Some(attempt()), None, None, false);
        assert_eq!(f, field());
        f.reconcile(None, None, None, false);
        assert_eq!(f, Field::default());
        let mut f = field();
        f.reconcile(
            Some(Attempt {
                number: 2,
                ..attempt()
            }),
            Some(player_key()),
            Some(3),
            true,
        );
        assert_eq!(f, Field::default());
    }
    #[test]
    fn puppetmaster_trial_effects_codec_rejects_layout_provenance_and_effect_forgery() {
        let mut f = field();
        assert!(f.apply_player_elemental(player_key(), Spell::Burn, 1));
        assert!(f.apply_spikes(3));
        let raw = f.encode().unwrap();
        for at in [0, 4, 5, 6, 7, 8, 52, 63, 92, 255] {
            let mut bad = raw;
            bad[at] ^= 1;
            assert!(Field::decode(&bad).is_err(), "offset {at}");
        }
        assert!(Field::decode(&raw[..255]).is_err());
        for range in [16..20, 20..24, 24..32, 32..40, 40..48, 48..52] {
            let mut bad = raw;
            bad[range.clone()].fill(0);
            assert!(Field::decode(&bad).is_err(), "range {range:?}");
        }
        for (offset, value) in [
            (64, ELEMENTAL_DURATION + 1),
            (66, 100),
            (76, ELEMENTAL_PERIOD),
            (76, 1),
            (78, 1),
            (88, SPIKES_DURATION + 1),
            (90, SPIKES_POWER + 1),
        ] {
            let mut bad = raw;
            bad[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
            assert!(Field::decode(&bad).is_err(), "effect offset {offset}");
        }
        let bad = Field {
            spikes: Spikes {
                remaining: 1,
                power: SPIKES_POWER,
            },
            ..Field::default()
        };
        assert!(bad.validate().is_err());
        let mut bad = raw;
        bad[88..90].fill(0);
        assert!(Field::decode(&bad).is_err());
    }
}
