//! Checked PCT status overflow, borrowing already allocated PFD target lives.
//! Original actors, paid receipts, conserve RNG and fallback accuracy RNG remain
//! in the frozen field. Converter pulse advancement remains an outer consumer.
use super::*;
use crate::puppetmaster_feedback::expanded::{key_order, Store, View as PfdView};
use std::sync::Arc;
pub const CAPACITY: usize = 105;
pub const RECORD_SIZE: usize = 5104;
const MAGIC: &[u8; 8] = b"FFXIPCO1";
const ROW_SIZE: usize = 48;
pub fn identity() -> u64 {
    crate::area::fingerprint(&[b"PCT-overflow-v1:64+105x48:resolved-PFD-keys:legacy-lanes:no-extra-actors-rng:used-empty-unbound-arrival".as_slice(),&super::identity().to_le_bytes()].concat())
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
            return Err("Noncanonical PCT overflow rows".into());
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
        self.legacy.pinned(key)
    }
    pub fn references_key(&self, key: Key) -> bool {
        self.pinned(key) || self.find(key).is_some()
    }
    pub fn flash(&self, key: Key) -> u16 {
        self.find(key)
            .filter(|c| c.flash_remaining > 0)
            .map_or(0, |c| c.flash_power)
    }
    pub fn slow(&self, key: Key) -> u16 {
        self.find(key)
            .filter(|c| c.slow_remaining > 0)
            .map_or(0, |c| c.slow_power)
    }
    pub fn stun(&self, key: Key) -> u16 {
        self.find(key).map_or(0, |c| c.stun_remaining)
    }
    pub fn validate(&self, pfd: &PfdView<'_>) -> Result<(), String> {
        pfd.validate()?;
        self.overflow.store.validate(pfd.world(), |c| c.key)?;
        if self.overflow.used() && !self.legacy.adopted() {
            return Err("PCT overflow lacks adopted policy".into());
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
        if self.legacy.scene != 0 && (self.legacy.scene, self.legacy.population) != pfd.world() {
            return Err("PCT field differs from PFD world".into());
        }
        for key in self.cells().filter_map(|c| c.key).chain(
            [self.legacy.player, self.legacy.hostile]
                .into_iter()
                .filter_map(|a| a.pending.and_then(|r| r.key)),
        ) {
            if pfd.find(key).is_none() {
                return Err("PCT cell or paid receipt lacks its allocated PFD life".into());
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
    pub fn ensure_cell(&mut self, pfd: &PfdView<'_>, key: Key) -> Result<(), String> {
        self.transaction(pfd, |l, o| ensure(l, o, pfd, key).map(|_| ()))
    }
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
                return Err("PCT cell update cannot replace its allocated PFD life".into());
            }
            Ok(out)
        })
    }
    pub fn remove(&mut self, pfd: &PfdView<'_>, key: Key) -> Result<bool, String> {
        self.transaction(pfd, |l, o| {
            if l.pinned(key) {
                return Err("PCT target is pinned by paid work".into());
            }
            if l.find(key).is_some() {
                return Ok(l.remove(key));
            }
            let Some(i) = o.store.data.cells.iter().position(|c| c.key == Some(key)) else {
                return Ok(false);
            };
            Arc::make_mut(&mut o.store.data).cells.remove(i);
            Ok(true)
        })
    }
    pub fn tick(&mut self, pfd: &PfdView<'_>) -> Result<(), String> {
        self.transaction(pfd, |l, o| {
            l.tick();
            if !o.is_empty() {
                for c in &mut Arc::make_mut(&mut o.store.data).cells {
                    c.tick();
                }
            }
            Ok(())
        })
    }
    pub fn arrive(&mut self, pfd: &PfdView<'_>) -> Result<(), String> {
        self.transaction(pfd, |l, o| {
            l.arrive();
            o.store.arrive();
            Ok(())
        })
    }
    pub fn roll_accuracy(&mut self, pfd: &PfdView<'_>, chance: u8) -> Result<bool, String> {
        self.transaction(pfd, |l, _| Ok(l.roll_accuracy(chance)))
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
    if !legacy.adopted()
        || (legacy.scene, legacy.population) != pfd.world()
        || legacy.scene == 0
        || pfd.find(key).is_none()
    {
        return Err("PCT allocation lacks its adopted world/resolved PFD life".into());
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
        return Err("PCT target status capacity exhausted".into());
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
    fn pup_expanded_pct_actual_spell_payment_overflow_cold_pins_and_cost_proof() {
        let mut rig = Rig::new();
        let keys = rig.native(33);
        rig.fill_dependants(&keys);
        let key = keys[32];
        rig.f.player.attack_key = Some(key);
        let quote = quote_spell(Action::Fire, true, true, true, 1, 1, 2).unwrap();
        let payment = quote.pay(rig.c.player.rng).unwrap();
        let mp = rig.pet.mp();
        assert!(rig.pet.begin_action(
            Action::Fire as u16,
            key.target,
            120,
            240,
            payment.paid_mp,
            0
        ));
        rig.c.player.rng = payment.rng_after;
        rig.c.player.pending = Some(Receipt {
            kind: ReceiptKind::Spell,
            action: Action::Fire as u16,
            target: key.target,
            key: Some(key),
            generation: rig.pet.generation(),
            scene: WORLD.0,
            population: WORLD.1,
            assembly: rig.assembly,
            fire: 0,
            ice: quote.ice,
            earth: 0,
            light: 0,
            dark: quote.dark,
            optic: quote.optic,
            base_mp: quote.base_mp,
            quoted_mp: quote.quoted_mp,
            paid_mp: payment.paid_mp,
            paid_hp: 0,
            rng_before: payment.rng_before,
            rng_after: payment.rng_after,
            roll: payment.roll,
            saving: payment.saving,
            conserver: quote.conserver,
            channeler: quote.channeler,
            ice_maker: quote.ice_maker,
        });
        assert!(rig.c.player.pending.unwrap().bound(rig.pet, rig.assembly));
        {
            let pfd = rig.f.expanded(&rig.fx);
            rig.c
                .expanded_mut(&mut rig.cx)
                .update_cell(&pfd, key, |c| {
                    c.flash_remaining = 300;
                    c.flash_power = 40;
                    c.slow_remaining = 600;
                    c.slow_power = 15;
                    c.stun_remaining = 120;
                    Ok(())
                })
                .unwrap();
        }
        for _ in 0..17 {
            rig.pet.tick();
            let pfd = rig.f.expanded(&rig.fx);
            rig.c.expanded_mut(&mut rig.cx).tick(&pfd).unwrap();
        }
        assert_eq!(rig.pet.mp(), mp - payment.paid_mp);
        let bytes = rig.bytes();
        let mut cold = rig.cold();
        assert_eq!(cold.bytes(), bytes);
        assert!(rig.retire(key).is_err());
        assert_eq!(rig.bytes(), bytes);
        for _ in 0..13 {
            rig.pet.tick();
            cold.pet.tick();
            let pfd = rig.f.expanded(&rig.fx);
            let cold_pfd = cold.f.expanded(&cold.fx);
            rig.c.expanded_mut(&mut rig.cx).tick(&pfd).unwrap();
            cold.c.expanded_mut(&mut cold.cx).tick(&cold_pfd).unwrap();
        }
        assert_eq!(rig.bytes(), cold.bytes());
        assert_eq!(rig.c.expanded(&rig.cx).flash(key), 40);
        assert_eq!(
            rig.c.expanded(&rig.cx).find(key).unwrap().flash_remaining,
            270
        );
        assert_eq!(rig.c.player.rng, payment.rng_after);
        let mut invalid = rig.c;
        invalid.player.pending.as_mut().unwrap().paid_mp += 1;
        assert!(Field::decode(&invalid.encode()).is_err());
        let mut bad = rig.cx.clone();
        Arc::make_mut(&mut bad.store.data).cells[0].flash_power = 41;
        assert!(rig
            .c
            .expanded(&bad)
            .validate(&rig.f.expanded(&rig.fx))
            .is_err());
        assert!(rig.pet.cancel_action());
        rig.c.player.pending = None;
        assert!(rig.retire(key).unwrap());
        assert_eq!(rig.pet.mp(), mp - payment.paid_mp);
        assert_eq!(rig.c.player.rng, payment.rng_after);
        assert!(rig.pet.recovery() > 0);
        rig.validate();
    }
    #[test]
    fn pup_expanded_pct_overflow_status_expiry_keeps_key_and_ordinary_emptying_world() {
        let mut rig = Rig::new();
        let keys = rig.native(33);
        rig.fill_dependants(&keys);
        let key = keys[32];
        {
            let pfd = rig.f.expanded(&rig.fx);
            rig.c
                .expanded_mut(&mut rig.cx)
                .update_cell(&pfd, key, |c| {
                    c.flash_remaining = 1;
                    c.flash_power = 40;
                    c.slow_remaining = 1;
                    c.slow_power = 15;
                    c.stun_remaining = 1;
                    Ok(())
                })
                .unwrap();
            rig.c.expanded_mut(&mut rig.cx).tick(&pfd).unwrap();
        }
        let cell = rig.c.expanded(&rig.cx).find(key).copied().unwrap();
        assert_eq!(
            cell,
            Cell {
                key: Some(key),
                ..Cell::default()
            }
        );
        assert_eq!(rig.cx.world(), Some(WORLD));
        assert_eq!(rig.cx.len(), 1);
        assert!(rig.retire(key).unwrap());
        assert!(rig.cx.used() && rig.cx.is_empty());
        assert_eq!(rig.cx.world(), Some(WORLD));
        assert_eq!(rig.cold().bytes(), rig.bytes());
    }
}
