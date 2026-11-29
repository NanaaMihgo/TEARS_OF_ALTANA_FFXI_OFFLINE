//! Checked PTK payload overflow. All targets resolve through the single PFD
//! allocator; existing conserve/skill/resistance streams and actors stay put.
use super::*;
use crate::puppetmaster_feedback::expanded::{key_order, Store, View as PfdView};
use std::sync::Arc;
pub const CAPACITY: usize = 105;
pub const RECORD_SIZE: usize = 6784;
const MAGIC: &[u8; 8] = b"FFXIPTO1";
const ROW_SIZE: usize = 64;
pub fn identity() -> u64 {
    crate::area::fingerprint(&[b"PTK-overflow-v1:64+105x64:resolved-PFD-keys:legacy-lanes:no-extra-actors-rng:used-empty-unbound-arrival".as_slice(),&super::identity().to_le_bytes()].concat())
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overflow {
    store: Store<Cell>,
}
impl Overflow {
    pub fn used(&self) -> bool {
        self.store.data.used
    }
    pub fn len(&self) -> usize {
        self.store.data.cells.len()
    }
    pub fn is_empty(&self) -> bool {
        self.store.data.cells.is_empty()
    }
    pub fn world(&self) -> Option<(u64, u64)> {
        self.used().then_some(self.store.data.world)
    }
    pub fn encode(&self, legacy: &Field, pfd: &PfdView<'_>) -> Result<Vec<u8>, String> {
        legacy.expanded(self).validate(pfd)?;
        self.store
            .encode(RECORD_SIZE, MAGIC, identity(), ROW_SIZE, encode_cell)
    }
    pub fn decode(bytes: &[u8], legacy: &Field, pfd: &PfdView<'_>) -> Result<Self, String> {
        let out = Self {
            store: Store::parse(bytes, RECORD_SIZE, MAGIC, identity(), ROW_SIZE, decode_cell)?,
        };
        if out.encode(legacy, pfd)?.as_slice() != bytes {
            return Err("Noncanonical PTK overflow rows".into());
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
    pub fn cells(&self) -> impl Iterator<Item = &Cell> + '_ {
        self.legacy
            .cells
            .iter()
            .filter(|c| c.key.is_some())
            .chain(self.overflow.store.data.cells.iter())
    }
    pub fn find(&self, key: Key) -> Option<&Cell> {
        self.cells().find(|c| c.key == Some(key))
    }
    pub fn pinned(&self, key: Key) -> bool {
        [self.legacy.player, self.legacy.hostile]
            .into_iter()
            .any(|a| a.pending.is_some_and(|r| r.key == Some(key)))
    }
    pub fn references_key(&self, key: Key) -> bool {
        self.pinned(key) || self.find(key).is_some()
    }
    pub fn effect(&self, key: Key, kind: EffectKind) -> Option<TimedEffect> {
        self.find(key)
            .map(|c| match kind {
                EffectKind::EvasionDown => c.evasion_down,
                EffectKind::IntelligenceDown => c.intelligence_down,
            })
            .filter(|e| e.remaining > 0)
    }
    pub fn dot(&self, key: Key) -> Option<TimedSpell> {
        self.find(key).map(|c| c.dot).filter(|d| d.remaining > 0)
    }
    pub fn periodic(&self, key: Key, spell: Spell) -> Option<TimedSpell> {
        let (f, _) = family(spell)?;
        let c = self.find(key)?;
        let d = if f == 0 { c.dot } else { c.regen };
        (d.remaining > 0).then_some(d)
    }
    pub fn validate(&self, pfd: &PfdView<'_>) -> Result<(), String> {
        pfd.validate()?;
        self.overflow.store.validate(pfd.world(), |c| c.key)?;
        if self.overflow.used() && !self.legacy.adopted() {
            return Err("PTK overflow lacks adopted policy".into());
        }
        if self.overflow.used() {
            let cells = self
                .legacy
                .cells
                .iter()
                .copied()
                .chain(self.overflow.store.data.cells.iter().copied())
                .collect::<Vec<_>>();
            self.legacy.validate_with_cells(&cells)?;
        } else {
            self.legacy.validate()?;
        }
        for a in [self.legacy.player, self.legacy.hostile] {
            if a.scene != 0 && (a.scene, a.population) != pfd.world() {
                return Err("PTK actor differs from its PFD world".into());
            }
        }
        for key in self.cells().filter_map(|c| c.key).chain(
            [self.legacy.player, self.legacy.hostile]
                .into_iter()
                .filter_map(|a| a.pending.and_then(|r| r.key)),
        ) {
            if pfd.find(key).is_none() {
                return Err("PTK effect or paid receipt lacks its allocated PFD life".into());
            }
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
        pfd: &PfdView<'_>,
        change: impl FnOnce(&mut Field, &mut Overflow) -> Result<T, String>,
    ) -> Result<T, String> {
        self.view().validate(pfd)?;
        let mut legacy = *self.legacy;
        let mut overflow = self.overflow.clone();
        let out = change(&mut legacy, &mut overflow)?;
        legacy.expanded(&overflow).validate(pfd)?;
        *self.legacy = legacy;
        *self.overflow = overflow;
        Ok(out)
    }
    /// The closure must create a real nonempty payload; key-only PTK cells remain
    /// invalid. Existing cells retain their exact old lane and target key.
    pub fn update_cell<T>(
        &mut self,
        pfd: &PfdView<'_>,
        key: Key,
        change: impl FnOnce(&mut Cell) -> Result<T, String>,
    ) -> Result<T, String> {
        self.transaction(pfd, |l, o| {
            let lane = ensure(l, o, pfd, key)?;
            let cell = match lane {
                Lane::Legacy(i) => &mut l.cells[i],
                Lane::Overflow(i) => &mut Arc::make_mut(&mut o.store.data).cells[i],
            };
            let out = change(cell)?;
            if cell.key != Some(key) {
                return Err("PTK cell update cannot replace its allocated PFD life".into());
            }
            Ok(out)
        })
    }
    pub fn set_effect(
        &mut self,
        pfd: &PfdView<'_>,
        key: Key,
        kind: EffectKind,
        power: u16,
        ticks: u16,
    ) -> Result<bool, String> {
        self.transaction(pfd, |l, o| {
            if !l.adopted() || power == 0 || power > MAX_POWER || ticks == 0 || ticks > MAX_EFFECT {
                return Err("Invalid PTK effect quote".into());
            }
            key.validate()?;
            let lane = ensure(l, o, pfd, key)?;
            let cell = match lane {
                Lane::Legacy(i) => &mut l.cells[i],
                Lane::Overflow(i) => &mut Arc::make_mut(&mut o.store.data).cells[i],
            };
            apply_effect(cell, key, kind, power, ticks)
        })
    }
    pub fn set_periodic(
        &mut self,
        pfd: &PfdView<'_>,
        key: Key,
        spell: Spell,
        ticks: u16,
    ) -> Result<bool, String> {
        self.transaction(pfd, |l, o| {
            key.validate()?;
            let (f, rank) = family(spell).ok_or("PTK periodic family")?;
            if f == 0
                && !matches!(
                    key.target,
                    Target::Friendly(Recipient::Player | Recipient::Companion(_))
                )
                || f == 1 && !matches!(key.target, Target::Enemy(_))
            {
                return Err("PTK periodic recipient".into());
            }
            if !l.adopted() || ticks == 0 || ticks > MAX_EFFECT {
                return Err("PTK periodic duration".into());
            }
            let lane = ensure(l, o, pfd, key)?;
            let cell = match lane {
                Lane::Legacy(i) => &mut l.cells[i],
                Lane::Overflow(i) => &mut Arc::make_mut(&mut o.store.data).cells[i],
            };
            apply_periodic(cell, key, spell, ticks, f, rank)
        })
    }
    pub fn remove(&mut self, pfd: &PfdView<'_>, key: Key) -> Result<bool, String> {
        self.transaction(pfd, |l, o| {
            if l.expanded(o).pinned(key) {
                return Err("PTK target is pinned by paid work".into());
            }
            if l.cells.iter().any(|c| c.key == Some(key)) {
                return Ok(l.remove(key));
            }
            let Some(i) = o.store.data.cells.iter().position(|c| c.key == Some(key)) else {
                return Ok(false);
            };
            Arc::make_mut(&mut o.store.data).cells.remove(i);
            Ok(true)
        })
    }
    pub fn tick(&mut self, pfd: &PfdView<'_>) -> Result<Vec<(Key, Spell)>, String> {
        self.transaction(pfd, |l, o| {
            let mut pulses = l.tick();
            if !o.is_empty() {
                let cells = &mut Arc::make_mut(&mut o.store.data).cells;
                for cell in cells.iter_mut() {
                    advance_cell(cell, &mut pulses);
                }
                cells.retain(|c| c.key.is_some());
            }
            Ok(pulses)
        })
    }
    pub fn arrive(&mut self, pfd: &PfdView<'_>) -> Result<(), String> {
        self.transaction(pfd, |l, o| {
            l.arrive();
            o.store.arrive();
            Ok(())
        })
    }
    pub fn roll_resist(&mut self, pfd: &PfdView<'_>, chance: u8) -> Result<bool, String> {
        self.transaction(pfd, |l, _| Ok(l.roll_resist(chance)))
    }
}
enum Lane {
    Legacy(usize),
    Overflow(usize),
}
fn ensure(
    legacy: &mut Field,
    overflow: &mut Overflow,
    pfd: &PfdView<'_>,
    key: Key,
) -> Result<Lane, String> {
    key.validate()?;
    if !legacy.adopted() || pfd.world().0 == 0 || pfd.find(key).is_none() {
        return Err("PTK allocation lacks its adopted world/resolved PFD life".into());
    }
    if let Some(i) = legacy.cells.iter().position(|c| c.key == Some(key)) {
        return Ok(Lane::Legacy(i));
    }
    if let Some(i) = overflow
        .store
        .data
        .cells
        .iter()
        .position(|c| c.key == Some(key))
    {
        return Ok(Lane::Overflow(i));
    }
    if let Some(i) = legacy.cells.iter().position(|c| *c == Cell::default()) {
        legacy.cells[i].key = Some(key);
        return Ok(Lane::Legacy(i));
    }
    if overflow.len() >= CAPACITY {
        return Err("PTK target effect capacity exhausted".into());
    }
    overflow.store.bind(pfd.world())?;
    let cells = &mut Arc::make_mut(&mut overflow.store.data).cells;
    cells.push(Cell {
        key: Some(key),
        ..Cell::default()
    });
    cells.sort_by_key(|c| key_order(c.key.unwrap()));
    Ok(Lane::Overflow(
        cells.iter().position(|c| c.key == Some(key)).unwrap(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puppetmaster_feedback::expanded::test_support::{Rig, WORLD};
    #[test]
    fn pup_expanded_ptk_actual_native_payment_overflow_cold_pins_and_rng_proof() {
        let mut rig = Rig::new();
        let keys = rig.native(33);
        rig.fill_dependants(&keys);
        let key = keys[32];
        rig.f.player.attack_key = Some(key);
        let spell = NativeSpell::AbsorbInt;
        let row = catalog::row(spell).unwrap();
        let quote = quote_spell(spell, true, false, true, 0, 1, 2).unwrap();
        let payment = rig.t.player.pay_quote(quote).unwrap();
        let mp = rig.pet.mp();
        assert!(rig.pet.begin_action(
            spell.action(),
            key.target,
            row.windup,
            row.recovery,
            payment.paid_mp,
            0
        ));
        rig.t.player.cadence = 1500;
        rig.t.player.pending = Some(Receipt {
            spell,
            target: key.target,
            key: Some(key),
            generation: rig.pet.generation(),
            scene: WORLD.0,
            population: WORLD.1,
            assembly: rig.assembly,
            windup: row.windup,
            recovery: row.recovery,
            cadence: 1500,
            base_mp: quote.base_mp,
            quoted_mp: quote.quoted_mp,
            paid_mp: payment.paid_mp,
            ice: quote.ice,
            dark: quote.dark,
            optic: quote.optic,
            channeler: quote.channeler,
            ice_maker: quote.ice_maker,
            conserver: quote.conserver,
            booster: false,
            rng_before: payment.rng_before,
            rng_after: payment.rng_after,
            roll: payment.roll,
            saving: payment.saving,
        });
        assert!(rig.t.player.pending.unwrap().bound(rig.pet, rig.assembly));
        for _ in 0..17 {
            rig.pet.tick();
            rig.t
                .expanded_mut(&mut rig.tx)
                .tick(&rig.f.expanded(&rig.fx))
                .unwrap();
        }
        let bytes = rig.bytes();
        let mut cold = rig.cold();
        assert_eq!(cold.bytes(), bytes);
        assert!(rig.retire(key).is_err());
        assert_eq!(rig.bytes(), bytes);
        for _ in 0..13 {
            rig.pet.tick();
            cold.pet.tick();
            let a = rig
                .t
                .expanded_mut(&mut rig.tx)
                .tick(&rig.f.expanded(&rig.fx))
                .unwrap();
            let b = cold
                .t
                .expanded_mut(&mut cold.tx)
                .tick(&cold.f.expanded(&cold.fx))
                .unwrap();
            assert_eq!(a, b);
        }
        assert_eq!(rig.bytes(), cold.bytes());
        assert_eq!(rig.pet.mp(), mp - payment.paid_mp);
        assert_eq!(rig.t.player.conserve_rng, payment.rng_after);
        assert_eq!(rig.t.player.cadence, 1470);
        let mut invalid = rig.t;
        invalid.player.pending.as_mut().unwrap().rng_after ^= 1;
        assert!(Field::decode(&invalid.encode()).is_err());
        assert!(rig.pet.cancel_action());
        rig.t.player.pending = None;
        assert!(rig.retire(key).unwrap());
        assert_eq!(rig.pet.mp(), mp - payment.paid_mp);
        assert_eq!(rig.t.player.conserve_rng, payment.rng_after);
        assert_eq!(rig.t.player.cadence, 1470);
        rig.validate();
    }
    #[test]
    fn pup_expanded_ptk_overflow_periodic_refresh_strength_expiry_and_lane_holes() {
        let mut rig = Rig::new();
        let keys = rig.native(33);
        rig.fill_dependants(&keys);
        let key = keys[32];
        {
            let pfd = rig.f.expanded(&rig.fx);
            assert!(rig
                .t
                .expanded_mut(&mut rig.tx)
                .set_periodic(&pfd, key, Spell::Regen, 600)
                .unwrap());
        }
        for _ in 0..17 {
            assert!(rig
                .t
                .expanded_mut(&mut rig.tx)
                .tick(&rig.f.expanded(&rig.fx))
                .unwrap()
                .is_empty());
        }
        let phase = rig
            .t
            .expanded(&rig.tx)
            .periodic(key, Spell::Regen)
            .unwrap()
            .phase;
        assert_eq!(phase, 163);
        let before = rig.bytes();
        {
            let pfd = rig.f.expanded(&rig.fx);
            assert!(!rig
                .t
                .expanded_mut(&mut rig.tx)
                .set_effect(&pfd, key, EffectKind::EvasionDown, 10, 600)
                .unwrap());
        }
        assert_eq!(rig.bytes(), before);
        {
            let pfd = rig.f.expanded(&rig.fx);
            assert!(rig
                .t
                .expanded_mut(&mut rig.tx)
                .set_periodic(&pfd, key, Spell::RegenII, 900)
                .unwrap());
        }
        assert_eq!(
            rig.t
                .expanded(&rig.tx)
                .periodic(key, Spell::RegenII)
                .unwrap()
                .phase,
            phase
        );
        assert!(rig.retire(keys[0]).unwrap());
        {
            let pfd = rig.f.expanded(&rig.fx);
            assert!(rig
                .t
                .expanded_mut(&mut rig.tx)
                .set_effect(&pfd, key, EffectKind::IntelligenceDown, 15, 500)
                .unwrap());
        }
        assert!(rig.t.cells.iter().all(|c| c.key != Some(key)));
        assert_eq!(rig.tx.len(), 1, "existing overflow cell stays put");
        let mut cold = rig.cold();
        for tick in 1..=phase {
            let a = rig
                .t
                .expanded_mut(&mut rig.tx)
                .tick(&rig.f.expanded(&rig.fx))
                .unwrap();
            let b = cold
                .t
                .expanded_mut(&mut cold.tx)
                .tick(&cold.f.expanded(&cold.fx))
                .unwrap();
            assert_eq!(a, b);
            if tick == phase {
                assert_eq!(a, vec![(key, Spell::RegenII)]);
            } else {
                assert!(a.is_empty());
            }
        }
        assert_eq!(rig.bytes(), cold.bytes());
        {
            let pfd = rig.f.expanded(&rig.fx);
            rig.t
                .expanded_mut(&mut rig.tx)
                .update_cell(&pfd, key, |c| {
                    c.regen.remaining = 1;
                    c.regen.phase = 1;
                    c.evasion_down = TimedEffect::default();
                    c.intelligence_down = TimedEffect::default();
                    Ok(())
                })
                .unwrap();
            assert!(
                rig.t
                    .expanded_mut(&mut rig.tx)
                    .tick(&pfd)
                    .unwrap()
                    .is_empty(),
                "expiry wins pulse tie"
            );
        }
        assert!(rig.tx.used() && rig.tx.is_empty());
        assert_eq!(rig.tx.world(), Some(WORLD));
        assert_eq!(rig.cold().bytes(), rig.bytes());
    }
}
