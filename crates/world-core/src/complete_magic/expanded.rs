//! Bounded checked expansion of the frozen complete-magic effect lanes.
//! 1215 is a rectangular storage bound: seven friendly recipients times nine
//! categories plus128 native recipients times nine categories. Existing target
//! permissions, category exclusivity and actual cast producers are unchanged.
//! No world, lifetime allocator, RNG or independent timer is invented here.
use super::*;
use std::{collections::BTreeSet, sync::Arc};

pub const CAPACITY: usize = 1087;
pub const TOTAL_CAPACITY: usize = 1215;
pub const NATIVE_CAPACITY: usize = 128;
pub const RECORD_SIZE: usize = 13108;
const HEADER: usize = 64;
const MAGIC: &[u8; 8] = b"FFXICMO1";

pub fn identity() -> u64 {
    let mut bytes=b"complete-effects-overflow-v1:64+1087x12:1215rectangular:actor-category-order:legacy-lanes:used-empty:cross-lane-opposition:no-new-grants".to_vec();
    bytes.extend_from_slice(&super::identity().to_le_bytes());
    crate::area::fingerprint(&bytes)
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Data {
    used: bool,
    rows: Vec<TimedEffect>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overflow {
    data: Arc<Data>,
}
impl Overflow {
    /// Tick only overflow rows; the legacy rows tick with their additional
    /// magic book exactly as before.
    pub fn tick_overflow(&mut self) {
        if self.data.rows.is_empty() {
            return;
        }
        let data = Arc::make_mut(&mut self.data);
        for row in &mut data.rows {
            row.remaining = row.remaining.saturating_sub(1);
        }
        data.rows.retain(|r| r.remaining > 0);
    }
    pub fn used(&self) -> bool {
        self.data.used
    }
    pub fn len(&self) -> usize {
        self.data.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.data.rows.is_empty()
    }
    /// Heap-allocated exact standalone extent. This does not change XMB2.
    pub fn encode(&self, legacy: &Effects) -> Result<Vec<u8>, String> {
        legacy.expanded(self).validate()?;
        let mut bytes = vec![0; RECORD_SIZE];
        if !self.used() {
            return Ok(bytes);
        }
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[12] = 1;
        bytes[16..24].copy_from_slice(&identity().to_le_bytes());
        bytes[24..26].copy_from_slice(&(self.len() as u16).to_le_bytes());
        for (i, row) in self.data.rows.iter().enumerate() {
            encode_row(&mut bytes[HEADER + i * 12..][..12], *row);
        }
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8], legacy: &Effects) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Wrong complete-magic overflow extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            let result = Self::default();
            legacy.expanded(&result).validate()?;
            return Ok(result);
        }
        let count = usize::from(u16::from_le_bytes(bytes[24..26].try_into().unwrap()));
        if &bytes[..8] != MAGIC
            || bytes[8..12] != 1u32.to_le_bytes()
            || bytes[12] != 1
            || bytes[16..24] != identity().to_le_bytes()
            || count > CAPACITY
        {
            return Err("Unknown complete-magic overflow revision/identity/count".into());
        }
        let rows = (0..count)
            .map(|i| decode_row(&bytes[HEADER + i * 12..][..12]))
            .collect();
        let result = Self {
            data: Arc::new(Data { used: true, rows }),
        };
        if result.encode(legacy)?.as_slice() != bytes {
            return Err("Noncanonical complete-magic overflow padding/rows".into());
        }
        Ok(result)
    }
}
pub struct View<'a> {
    legacy: &'a Effects,
    overflow: &'a Overflow,
}
pub struct ViewMut<'a> {
    legacy: &'a mut Effects,
    overflow: &'a mut Overflow,
}
impl Effects {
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
    pub fn used(&self) -> bool {
        self.legacy.used() || self.overflow.used()
    }
    pub fn rows(&self) -> impl Iterator<Item = TimedEffect> + '_ {
        self.legacy
            .rows()
            .chain(self.overflow.data.rows.iter().copied())
    }
    pub fn at(&self, actor: u32, category: u16) -> Option<TimedEffect> {
        self.rows()
            .find(|r| r.actor == actor && Spell::decode(r.spell).is_ok_and(|s| slot(s) == category))
    }
    pub fn has(&self, actor: u32, spell: Spell) -> bool {
        self.rows()
            .any(|r| r.actor == actor && r.spell == spell as u16)
    }
    /// Stronger/opposed suppression is a normal refusal. Missing structural
    /// storage or an invalid retained-effect request is an error, never a drop.
    pub fn can_apply(&self, actor: u32, spell: Spell, power: u16) -> Result<bool, String> {
        self.validate()?;
        validate_request(actor, spell, power)?;
        if self
            .at(actor, slot(spell))
            .is_some_and(|r| r.strength > power)
        {
            return Ok(false);
        }
        if elemental(spell).is_some_and(|(_, suppressor)| self.has(actor, suppressor)) {
            return Ok(false);
        }
        if actor > 6
            && !self.rows().any(|r| r.actor == actor)
            && self
                .rows()
                .filter(|r| r.actor > 6)
                .map(|r| r.actor)
                .collect::<BTreeSet<_>>()
                .len()
                >= NATIVE_CAPACITY
        {
            return Err("Complete-magic native recipient capacity exhausted".into());
        }
        if self.at(actor, slot(spell)).is_none()
            && self.legacy.rows.iter().all(|r| r.spell != 0)
            && self.overflow.len() >= CAPACITY
        {
            return Err("Complete-magic effect capacity exhausted".into());
        }
        Ok(true)
    }
    pub fn resistance_adjustment(&self, id: u32, spell: Spell) -> i16 {
        let mut result = crate::campaign_magic::elemental_resistance_adjustment(id, spell);
        if self.has(id, Spell::Shock) {
            result -= 5;
        }
        if self.has(id, Spell::Burn) && spell.elemental_attack() {
            result -= 5;
        }
        if self.at(id, 18).is_some_and(|r| {
            Spell::decode(r.spell)
                .is_ok_and(|old| old.definition().effect == spell.definition().effect)
        }) {
            result -= 15;
        }
        result
    }
    pub fn validate(&self) -> Result<(), String> {
        self.legacy.validate()?;
        if !self.overflow.used() {
            return if self.overflow.is_empty() {
                Ok(())
            } else {
                Err("Unactivated complete-magic overflow contains effects".into())
            };
        }
        if self.overflow.len() > CAPACITY {
            return Err("Complete-magic overflow capacity exceeded".into());
        }
        let mut keys = self
            .legacy
            .rows()
            .map(|r| {
                (
                    r.actor,
                    slot(Spell::decode(r.spell).expect("validated legacy effect")),
                )
            })
            .collect::<BTreeSet<_>>();
        let mut previous = None;
        for row in &self.overflow.data.rows {
            let spell = Spell::decode(row.spell)?;
            validate_request(row.actor, spell, row.strength)?;
            let key = (row.actor, slot(spell));
            if row.remaining == 0
                || row.remaining > duration(spell)
                || previous.is_some_and(|p| p >= key)
                || !keys.insert(key)
            {
                return Err("Invalid, duplicate or unsorted complete-magic overflow effect".into());
            }
            previous = Some(key);
        }
        if self
            .rows()
            .filter(|r| r.actor > 6)
            .map(|r| r.actor)
            .collect::<BTreeSet<_>>()
            .len()
            > NATIVE_CAPACITY
        {
            return Err("Too many complete-magic native recipients".into());
        }
        for row in self.rows() {
            if (235..=240).contains(&row.spell)
                && self.has(
                    row.actor,
                    Spell::decode(if row.spell == 240 { 235 } else { row.spell + 1 })?,
                )
            {
                return Err("Opposed complete-magic effects cross legacy/overflow lanes".into());
            }
        }
        Ok(())
    }
    /// Authenticates the supplied native census only. It neither discovers
    /// actors nor proves their HP/access/career/earned spell source or world.
    pub fn validate_context(&self, native_ids: &[u32]) -> Result<(), String> {
        self.validate()?;
        let actual = native_ids.iter().copied().collect::<BTreeSet<_>>();
        if native_ids.len() > NATIVE_CAPACITY
            || actual.len() != native_ids.len()
            || native_ids.iter().any(|id| *id <= 6)
        {
            return Err("Invalid complete-magic actual native census".into());
        }
        if self
            .rows()
            .any(|r| r.actor > 6 && !actual.contains(&r.actor))
        {
            return Err("Complete-magic effect lacks its actual native owner".into());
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
        operation: impl FnOnce(&mut Effects, &mut Overflow) -> Result<T, String>,
    ) -> Result<T, String> {
        self.view().validate()?;
        let mut legacy = *self.legacy;
        let mut overflow = self.overflow.clone();
        let result = operation(&mut legacy, &mut overflow)?;
        legacy.expanded(&overflow).validate()?;
        *self.legacy = legacy;
        *self.overflow = overflow;
        Ok(result)
    }
    pub fn apply(&mut self, actor: u32, spell: Spell, power: u16) -> Result<bool, String> {
        self.transaction(|legacy, overflow| {
            if !legacy.expanded(overflow).can_apply(actor, spell, power)? {
                return Ok(false);
            }
            // Admission space is checked before removing an opposed effect.
            // Existing categories are found again after any dense-row removal,
            // and keep their old owning lane even when legacy holes open.
            if let Some((opposed, _)) = elemental(spell) {
                remove(legacy, overflow, actor, slot(opposed));
            }
            let row = TimedEffect {
                actor,
                spell: spell as u16,
                remaining: duration(spell),
                strength: power,
            };
            if let Some(i) = legacy.rows.iter().position(|r| {
                r.spell != 0
                    && r.actor == actor
                    && slot(Spell::decode(r.spell).unwrap()) == slot(spell)
            }) {
                legacy.rows[i] = row;
            } else if let Some(i) = overflow.data.rows.iter().position(|r| {
                r.actor == actor && slot(Spell::decode(r.spell).unwrap()) == slot(spell)
            }) {
                Arc::make_mut(&mut overflow.data).rows[i] = row;
            } else if let Some(i) = legacy.rows.iter().position(|r| r.spell == 0) {
                legacy.rows[i] = row;
            } else {
                let data = Arc::make_mut(&mut overflow.data);
                data.used = true;
                data.rows.push(row);
                data.rows
                    .sort_by_key(|r| (r.actor, slot(Spell::decode(r.spell).unwrap())));
            }
            Ok(true)
        })
    }
    pub fn remove(&mut self, actor: u32, category: u16) -> Result<bool, String> {
        self.transaction(|l, o| Ok(remove(l, o, actor, category)))
    }
    pub fn shorten(&mut self, actor: u32, spell: Spell, divisor: u16) -> Result<(), String> {
        self.transaction(|l, o| {
            l.shorten(actor, spell, divisor);
            if o.data
                .rows
                .iter()
                .any(|r| r.actor == actor && r.spell == spell as u16)
            {
                for row in &mut Arc::make_mut(&mut o.data).rows {
                    if row.actor == actor && row.spell == spell as u16 {
                        row.remaining = (row.remaining / u32::from(divisor.max(1))).max(1);
                    }
                }
            }
            Ok(())
        })
    }
    pub fn clear_actor(&mut self, actor: u32, keep_reraise: bool) -> Result<(), String> {
        self.transaction(|l, o| {
            l.clear_actor(actor, keep_reraise);
            if o.data.rows.iter().any(|r| {
                r.actor == actor && !(keep_reraise && slot(Spell::decode(r.spell).unwrap()) == 4)
            }) {
                Arc::make_mut(&mut o.data).rows.retain(|r| {
                    r.actor != actor || keep_reraise && slot(Spell::decode(r.spell).unwrap()) == 4
                });
            }
            Ok(())
        })
    }
    pub fn clear_enemies(&mut self) -> Result<(), String> {
        self.transaction(|l, o| {
            l.clear_enemies();
            if o.data.rows.iter().any(|r| r.actor > 6) {
                Arc::make_mut(&mut o.data).rows.retain(|r| r.actor <= 6);
            }
            Ok(())
        })
    }
    /// Integration must substitute this for the old Effects tick, not call it
    /// in addition to AdditionalMagic::tick's existing effect clock.
    pub fn tick(&mut self) -> Result<(), String> {
        self.transaction(|l, o| {
            l.tick();
            if !o.is_empty() {
                let data = Arc::make_mut(&mut o.data);
                for row in &mut data.rows {
                    row.remaining = row.remaining.saturating_sub(1);
                }
                data.rows.retain(|r| r.remaining > 0);
            }
            Ok(())
        })
    }
}
fn validate_request(actor: u32, spell: Spell, power: u16) -> Result<(), String> {
    if !contains(spell)
        || slot(spell) == 0
        || duration(spell) == 0
        || power == 0
        || power > strength(spell, 75)
        || (friendly(spell) && actor > 6)
        || (!friendly(spell) && actor <= 6)
    {
        return Err("Invalid complete-magic effect source/target/power".into());
    }
    Ok(())
}
fn elemental(spell: Spell) -> Option<(Spell, Spell)> {
    Some(match spell {
        Spell::Burn => (Spell::Frost, Spell::Drown),
        Spell::Frost => (Spell::Choke, Spell::Burn),
        Spell::Choke => (Spell::Rasp, Spell::Frost),
        Spell::Rasp => (Spell::Shock, Spell::Choke),
        Spell::Shock => (Spell::Drown, Spell::Rasp),
        Spell::Drown => (Spell::Burn, Spell::Shock),
        _ => return None,
    })
}
fn remove(legacy: &mut Effects, overflow: &mut Overflow, actor: u32, category: u16) -> bool {
    let old = legacy.remove(actor, category);
    let extra = overflow
        .data
        .rows
        .iter()
        .any(|r| r.actor == actor && slot(Spell::decode(r.spell).unwrap()) == category);
    if extra {
        Arc::make_mut(&mut overflow.data)
            .rows
            .retain(|r| r.actor != actor || slot(Spell::decode(r.spell).unwrap()) != category);
    }
    old || extra
}
fn encode_row(bytes: &mut [u8], row: TimedEffect) {
    bytes[..4].copy_from_slice(&row.actor.to_le_bytes());
    bytes[4..6].copy_from_slice(&row.spell.to_le_bytes());
    bytes[6..10].copy_from_slice(&row.remaining.to_le_bytes());
    bytes[10..12].copy_from_slice(&row.strength.to_le_bytes());
}
fn decode_row(bytes: &[u8]) -> TimedEffect {
    TimedEffect {
        actor: u32::from_le_bytes(bytes[..4].try_into().unwrap()),
        spell: u16::from_le_bytes(bytes[4..6].try_into().unwrap()),
        remaining: u32::from_le_bytes(bytes[6..10].try_into().unwrap()),
        strength: u16::from_le_bytes(bytes[10..12].try_into().unwrap()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn add(legacy: &mut Effects, overflow: &mut Overflow, actor: u32, spell: Spell) {
        assert!(legacy
            .expanded_mut(overflow)
            .apply(actor, spell, strength(spell, 75))
            .unwrap());
    }
    fn filled(spell: Spell) -> (Effects, Overflow) {
        let mut legacy = Effects::default();
        let mut overflow = Overflow::default();
        for actor in 1000..1128 {
            add(&mut legacy, &mut overflow, actor, spell);
        }
        assert!(!overflow.used());
        (legacy, overflow)
    }
    #[test]
    fn complete_expanded_unused_matches_old_apply_suppression_clocks_and_bytes() {
        let mut old = Effects::default();
        let mut legacy = old;
        let mut overflow = Overflow::default();
        for (actor, spell) in [
            (1000, Spell::Frost),
            (1000, Spell::Burn),
            (1000, Spell::Frost),
            (1000, Spell::Choke),
            (1000, Spell::Flare),
            (0, Spell::ReraiseIII),
            (0, Spell::PhalanxII),
        ] {
            assert_eq!(
                old.apply(actor, spell, strength(spell, 75)),
                legacy
                    .expanded_mut(&mut overflow)
                    .apply(actor, spell, strength(spell, 75))
                    .unwrap()
            );
            assert_eq!(legacy.encode().unwrap(), old.encode().unwrap());
        }
        assert!(
            !legacy
                .expanded(&overflow)
                .can_apply(1000, Spell::Frost, 5)
                .unwrap(),
            "checked query reflects actual suppressor refusal"
        );
        for _ in 0..181 {
            old.tick();
            legacy.expanded_mut(&mut overflow).tick().unwrap();
            assert_eq!(old, legacy);
        }
        old.shorten(1000, Spell::Flare, 0);
        legacy
            .expanded_mut(&mut overflow)
            .shorten(1000, Spell::Flare, 0)
            .unwrap();
        assert_eq!(old, legacy);
        assert_eq!(
            old.remove(1000, 18),
            legacy.expanded_mut(&mut overflow).remove(1000, 18).unwrap()
        );
        old.clear_actor(0, true);
        legacy
            .expanded_mut(&mut overflow)
            .clear_actor(0, true)
            .unwrap();
        assert_eq!(old, legacy);
        assert!(!overflow.used());
        assert!(overflow.encode(&legacy).unwrap().iter().all(|b| *b == 0));
    }
    #[test]
    fn complete_expanded_128_native_six_legal_hostile_categories_and_rectangular_friendly_basis() {
        let mut legacy = Effects::default();
        let mut overflow = Overflow::default();
        let mut catalog: Vec<_> = include_str!("../../content/campaign/enemies.txt")
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                if words.next()? != "spawn" {
                    return None;
                }
                words.next()?;
                u32::from_str_radix(words.next()?.strip_prefix("0x")?, 16).ok()
            })
            .collect();
        catalog.sort_unstable();
        catalog.dedup();
        assert!(catalog.len() > 128);
        for id in &catalog[..129] {
            crate::enemies::builtin().unwrap().actor(*id).unwrap();
        }
        let native = catalog[..128].to_vec();
        // Typed domain capacity fixture, not proof of learned jobs, source
        // acquisition, ordinary cast targeting, timers or a loaded128-body area.
        // Three alternating elemental ailments are the maximum independent set
        // of the six-cycle; all six must never be fabricated as simultaneous.
        for actor in &native {
            for spell in [
                Spell::Burn,
                Spell::Choke,
                Spell::Shock,
                Spell::BioIII,
                Spell::BlindII,
                Spell::Flare,
            ] {
                add(&mut legacy, &mut overflow, *actor, spell);
            }
        }
        assert_eq!(legacy.expanded(&overflow).rows().count(), 128 * 6);
        // Old Effects validation admits nine friendly categories per recipient.
        // This is structural codec coverage: Reraise/Deodorize/Spikes ordinary
        // player producers remain self-only, and no permission is granted here.
        for actor in 0..7 {
            for spell in [
                Spell::Barfira,
                Spell::Barvira,
                Spell::PhalanxII,
                Spell::ReraiseIII,
                Spell::Invisible,
                Spell::Sneak,
                Spell::Deodorize,
                Spell::BlazeSpikes,
                Spell::Auspice,
            ] {
                add(&mut legacy, &mut overflow, actor, spell);
            }
        }
        assert_eq!(TOTAL_CAPACITY, 7 * 9 + 128 * 9);
        assert_eq!(legacy.expanded(&overflow).rows().count(), 831);
        assert_eq!(overflow.len(), 831 - EFFECTS);
        legacy
            .expanded(&overflow)
            .validate_context(&native)
            .unwrap();
        let before = legacy.expanded(&overflow).rows().collect::<Vec<_>>();
        let mut cold_legacy = Effects::decode(&legacy.encode().unwrap()).unwrap();
        let mut cold = Overflow::decode(&overflow.encode(&legacy).unwrap(), &cold_legacy).unwrap();
        legacy.expanded_mut(&mut overflow).tick().unwrap();
        cold_legacy.expanded_mut(&mut cold).tick().unwrap();
        assert_eq!((legacy, overflow.clone()), (cold_legacy, cold));
        for row in legacy.expanded(&overflow).rows() {
            let old = before
                .iter()
                .find(|old| old.actor == row.actor && old.spell == row.spell)
                .unwrap();
            assert_eq!(row.remaining, old.remaining - 1);
        }
        let before = (legacy, overflow.clone());
        assert!(legacy
            .expanded(&overflow)
            .can_apply(catalog[128], Spell::BioIII, 15)
            .is_err());
        assert!(legacy
            .expanded_mut(&mut overflow)
            .apply(catalog[128], Spell::BioIII, 15)
            .is_err());
        assert_eq!((legacy, overflow.clone()), before);
        assert!(legacy
            .expanded(&overflow)
            .validate_context(&native[..127])
            .is_err());
        let mut duplicate = native.clone();
        duplicate[127] = duplicate[0];
        assert!(legacy
            .expanded(&overflow)
            .validate_context(&duplicate)
            .is_err());
        assert!(legacy
            .expanded(&overflow)
            .validate_context(&catalog[..129])
            .is_err());
    }
    #[test]
    fn complete_expanded_cross_lane_suppressor_is_atomic_and_codec_rejects_opposition() {
        let (mut legacy, mut overflow) = filled(Spell::Burn);
        add(&mut legacy, &mut overflow, 1000, Spell::Choke);
        let before = (legacy, overflow.clone());
        assert!(!legacy
            .expanded(&overflow)
            .can_apply(1000, Spell::Frost, 5)
            .unwrap());
        assert!(!legacy
            .expanded_mut(&mut overflow)
            .apply(1000, Spell::Frost, 5)
            .unwrap());
        assert_eq!(
            (legacy, overflow.clone()),
            before,
            "suppression must not remove opposed overflow Choke"
        );
        let mut invalid = overflow.clone();
        Arc::make_mut(&mut invalid.data).rows[0].spell = Spell::Frost as u16;
        assert!(legacy.expanded(&invalid).validate().is_err());
        let mut bytes = overflow.encode(&legacy).unwrap();
        bytes[HEADER + 4..HEADER + 6].copy_from_slice(&(Spell::Frost as u16).to_le_bytes());
        assert!(Overflow::decode(&bytes, &legacy).is_err());
        let (mut legacy, mut overflow) = filled(Spell::Frost);
        add(&mut legacy, &mut overflow, 1000, Spell::Rasp);
        let old_extra = overflow.clone();
        add(&mut legacy, &mut overflow, 1000, Spell::Burn);
        assert!(!legacy.expanded(&overflow).has(1000, Spell::Frost));
        assert!(legacy.expanded(&overflow).has(1000, Spell::Burn));
        assert_eq!(
            overflow, old_extra,
            "removing opposed legacy Frost must not move the unrelated overflow Rasp"
        );
    }
    #[test]
    fn complete_expanded_stronger_updates_stay_in_overflow_across_legacy_holes_and_cow() {
        let (mut legacy, mut overflow) = filled(Spell::BioIII);
        assert!(legacy
            .expanded_mut(&mut overflow)
            .apply(0, Spell::Phalanx, 20)
            .unwrap());
        let original = overflow.clone();
        let original_legacy = legacy;
        assert!(Arc::ptr_eq(&overflow.data, &original.data));
        legacy
            .expanded_mut(&mut overflow)
            .clear_actor(1001, false)
            .unwrap();
        assert!(legacy
            .expanded_mut(&mut overflow)
            .apply(0, Spell::PhalanxII, 30)
            .unwrap());
        assert_eq!(overflow.len(), 1);
        assert!(legacy.at(0, 3).is_none());
        assert!(!Arc::ptr_eq(&overflow.data, &original.data));
        assert_eq!(
            original_legacy
                .expanded(&original)
                .at(0, 3)
                .unwrap()
                .strength,
            20
        );
        let before = (legacy, overflow.clone());
        assert!(!legacy
            .expanded(&overflow)
            .can_apply(0, Spell::Phalanx, 20)
            .unwrap());
        assert!(!legacy
            .expanded_mut(&mut overflow)
            .apply(0, Spell::Phalanx, 20)
            .unwrap());
        assert_eq!((legacy, overflow.clone()), before);
        legacy.expanded_mut(&mut overflow).clear_enemies().unwrap();
        assert!(!legacy.used());
        assert_eq!(legacy.expanded(&overflow).rows().count(), 1);
        assert_eq!(
            legacy.expanded(&overflow).at(0, 3).unwrap().spell,
            Spell::PhalanxII as u16
        );
        assert!(legacy
            .expanded_mut(&mut overflow)
            .apply(0, Spell::PhalanxII, 30)
            .unwrap());
        assert!(
            legacy.at(0, 3).is_none(),
            "character copying plus enemy clear must not backfill friendly lanes"
        );
        let cold = Overflow::decode(&overflow.encode(&legacy).unwrap(), &legacy).unwrap();
        assert_eq!(cold, overflow);
    }
    #[test]
    fn complete_expanded_strict_extent_padding_sort_categories_and_world_context() {
        let (mut legacy, mut overflow) = filled(Spell::BioIII);
        add(&mut legacy, &mut overflow, 0, Spell::PhalanxII);
        add(&mut legacy, &mut overflow, 0, Spell::ReraiseIII);
        let bytes = overflow.encode(&legacy).unwrap();
        assert_eq!(bytes.len(), RECORD_SIZE);
        for offset in [13, 26, 40, HEADER + overflow.len() * 12, RECORD_SIZE - 1] {
            let mut invalid = bytes.clone();
            invalid[offset] ^= 1;
            assert!(
                Overflow::decode(&invalid, &legacy).is_err(),
                "offset{offset}"
            );
        }
        assert!(Overflow::decode(&bytes[..bytes.len() - 1], &legacy).is_err());
        let mut count = bytes.clone();
        count[24..26].copy_from_slice(&((CAPACITY + 1) as u16).to_le_bytes());
        assert!(Overflow::decode(&count, &legacy).is_err());
        let mut swapped = bytes.clone();
        swapped[HEADER..HEADER + 12].copy_from_slice(&bytes[HEADER + 12..HEADER + 24]);
        swapped[HEADER + 12..HEADER + 24].copy_from_slice(&bytes[HEADER..HEADER + 12]);
        assert!(Overflow::decode(&swapped, &legacy).is_err());
        let mut duplicate = overflow.clone();
        Arc::make_mut(&mut duplicate.data).rows[0] = legacy.rows[0];
        assert!(legacy.expanded(&duplicate).validate().is_err());
        for (actor, spell, power) in [
            (7, Spell::Phalanx, 30),
            (0, Spell::Burn, 5),
            (1000, Spell::Cure, 1),
            (0, Spell::Phalanx, 0),
            (0, Spell::Phalanx, 31),
        ] {
            let before = (legacy, overflow.clone());
            assert!(legacy
                .expanded(&overflow)
                .can_apply(actor, spell, power)
                .is_err());
            assert!(legacy
                .expanded_mut(&mut overflow)
                .apply(actor, spell, power)
                .is_err());
            assert_eq!((legacy, overflow.clone()), before);
        }
    }
    #[test]
    fn complete_expanded_reraise_retention_minimum_shortening_expiry_and_used_empty() {
        let (mut legacy, mut overflow) = filled(Spell::BioIII);
        add(&mut legacy, &mut overflow, 0, Spell::ReraiseIII);
        add(&mut legacy, &mut overflow, 0, Spell::PhalanxII);
        legacy
            .expanded_mut(&mut overflow)
            .clear_actor(0, true)
            .unwrap();
        assert!(legacy.expanded(&overflow).has(0, Spell::ReraiseIII));
        assert!(!legacy.expanded(&overflow).has(0, Spell::PhalanxII));
        legacy.expanded_mut(&mut overflow).clear_enemies().unwrap();
        legacy
            .expanded_mut(&mut overflow)
            .shorten(0, Spell::ReraiseIII, u16::MAX)
            .unwrap();
        assert_eq!(legacy.expanded(&overflow).at(0, 4).unwrap().remaining, 3);
        for _ in 0..3 {
            legacy.expanded_mut(&mut overflow).tick().unwrap();
        }
        assert_eq!(legacy.expanded(&overflow).rows().count(), 0);
        assert!(overflow.used());
        assert!(overflow.is_empty());
        assert!(legacy.expanded(&overflow).used());
        let bytes = overflow.encode(&legacy).unwrap();
        assert!(bytes.iter().any(|b| *b != 0));
        assert_eq!(Overflow::decode(&bytes, &legacy).unwrap(), overflow);
    }
    #[test]
    fn complete_expanded_combined_resistance_projection_matches_existing_consumers() {
        let (mut legacy, mut overflow) = filled(Spell::BioIII);
        for spell in [Spell::Shock, Spell::Burn, Spell::Flare] {
            add(&mut legacy, &mut overflow, 1000, spell);
        }
        for spell in [Spell::Fire, Spell::Flare, Spell::Cure] {
            let base = crate::campaign_magic::elemental_resistance_adjustment(1000, spell);
            let weak = i16::from(spell.elemental_attack()) * 5;
            let ancient = if Spell::Flare.definition().effect == spell.definition().effect {
                15
            } else {
                0
            };
            assert_eq!(
                legacy
                    .expanded(&overflow)
                    .resistance_adjustment(1000, spell),
                base - 5 - weak - ancient
            );
        }
        let mut old = Effects::default();
        for spell in [Spell::Shock, Spell::Burn, Spell::Flare] {
            assert!(old.apply(1000, spell, strength(spell, 75)));
        }
        for spell in [Spell::Fire, Spell::Flare, Spell::Cure] {
            assert_eq!(
                legacy
                    .expanded(&overflow)
                    .resistance_adjustment(1000, spell),
                super::super::resistance_adjustment(old, 1000, spell)
            );
        }
    }
}
