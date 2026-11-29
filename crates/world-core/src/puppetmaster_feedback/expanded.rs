//! Coordinated, standalone PFD target overflow. The old next_epoch is the only
//! allocator; actor receipts and observations stay in their original record.
//! These domain views do not authenticate earned assemblies or actual HP/access.
use super::*;
use std::sync::Arc;

pub const CAPACITY: usize = 105;
pub const TOTAL_CAPACITY: usize = 137;
pub const RECORD_SIZE: usize = 10144;
const MAGIC: &[u8; 8] = b"FFXIPFO1";
const ROW_SIZE: usize = 96;
pub fn identity() -> u64 {
    crate::area::fingerprint(&[b"PFD-overflow-v1:64+105x96:typed-fields-epoch:legacy-lanes:single-allocator:used-empty-unbound-arrival".as_slice(),&super::identity().to_le_bytes()].concat())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Data<C> {
    pub used: bool,
    pub world: (u64, u64),
    pub cells: Vec<C>,
}
impl<C> Default for Data<C> {
    fn default() -> Self {
        Self {
            used: false,
            world: (0, 0),
            cells: Vec::new(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Store<C> {
    pub data: Arc<Data<C>>,
}
impl<C> Default for Store<C> {
    fn default() -> Self {
        Self {
            data: Arc::new(Data::default()),
        }
    }
}
impl<C: Clone + PartialEq> Store<C> {
    pub fn validate(
        &self,
        world: (u64, u64),
        key: impl Fn(&C) -> Option<Key>,
    ) -> Result<(), String> {
        if !self.data.used {
            return if *self.data == Data::default() {
                Ok(())
            } else {
                Err("Unused PUP overflow contains state".into())
            };
        }
        if self.data.cells.len() > CAPACITY
            || (self.data.world.0 == 0) != (self.data.world.1 == 0)
            || self.data.world == (0, 0) && !self.data.cells.is_empty()
            || self.data.world != (0, 0) && self.data.world != world
        {
            return Err("PUP overflow capacity/world binding mismatch".into());
        }
        let mut previous = None;
        for cell in &self.data.cells {
            let key = key(cell).ok_or("PUP overflow cell has no target lifetime")?;
            key.validate()?;
            let order = key_order(key);
            if previous.is_some_and(|old| old >= order) {
                return Err("Unsorted or duplicate PUP overflow cell".into());
            }
            previous = Some(order);
        }
        Ok(())
    }
    pub fn bind(&mut self, world: (u64, u64)) -> Result<(), String> {
        if world.0 == 0 || world.1 == 0 || self.data.world != (0, 0) && self.data.world != world {
            return Err("Bind PUP overflow to its actual PFD world first".into());
        }
        let data = Arc::make_mut(&mut self.data);
        data.used = true;
        data.world = world;
        Ok(())
    }
    pub fn arrive(&mut self) {
        if self.data.used {
            let data = Arc::make_mut(&mut self.data);
            data.cells.clear();
            data.world = (0, 0);
        }
    }
    pub fn encode(
        &self,
        size: usize,
        magic: &[u8; 8],
        identity: u64,
        width: usize,
        encode: impl Fn(C, &mut [u8]),
    ) -> Result<Vec<u8>, String> {
        if self.data.cells.len() > CAPACITY {
            return Err("PUP overflow cell capacity exceeded".into());
        }
        let mut bytes = vec![0; size];
        if !self.data.used {
            return Ok(bytes);
        }
        bytes[..8].copy_from_slice(magic);
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[12] = 1;
        bytes[16..24].copy_from_slice(&identity.to_le_bytes());
        bytes[24..32].copy_from_slice(&self.data.world.0.to_le_bytes());
        bytes[32..40].copy_from_slice(&self.data.world.1.to_le_bytes());
        bytes[40..42].copy_from_slice(&(self.data.cells.len() as u16).to_le_bytes());
        for (i, cell) in self.data.cells.iter().enumerate() {
            encode(cell.clone(), &mut bytes[64 + i * width..][..width]);
        }
        Ok(bytes)
    }
    pub fn parse(
        bytes: &[u8],
        size: usize,
        magic: &[u8; 8],
        identity: u64,
        width: usize,
        decode: impl Fn(&[u8]) -> Result<C, String>,
    ) -> Result<Self, String> {
        if bytes.len() != size {
            return Err("Wrong PUP overflow extent".into());
        }
        if bytes.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        let count = usize::from(u16::from_le_bytes(bytes[40..42].try_into().unwrap()));
        if &bytes[..8] != magic
            || bytes[8..12] != 1u32.to_le_bytes()
            || bytes[12] != 1
            || bytes[16..24] != identity.to_le_bytes()
            || count > CAPACITY
        {
            return Err("Unknown PUP overflow header/revision/policy/count".into());
        }
        let world = (
            u64::from_le_bytes(bytes[24..32].try_into().unwrap()),
            u64::from_le_bytes(bytes[32..40].try_into().unwrap()),
        );
        let cells = (0..count)
            .map(|i| decode(&bytes[64 + i * width..][..width]))
            .collect::<Result<Vec<_>, _>>()?;
        let out = Self {
            data: Arc::new(Data {
                used: true,
                world,
                cells,
            }),
        };
        // Module-specific encode checks every row's reserved bytes after full
        // contextual validation; header and unused slots are checked here.
        if bytes[13..16]
            .iter()
            .chain(&bytes[42..64])
            .chain(&bytes[64 + count * width..])
            .any(|n| *n != 0)
        {
            return Err("Nonzero PUP overflow reserved bytes".into());
        }
        Ok(out)
    }
}
pub(crate) fn target_order(target: Target) -> (u8, u32, u32) {
    match target {
        Target::Enemy(id) => (0, id, 0),
        Target::Friendly(Recipient::Player) => (1, 0, 0),
        Target::Friendly(Recipient::Companion(m)) => (2, m as u32, 0),
        Target::Friendly(Recipient::PlayerPet { generation }) => (3, 0, generation),
        Target::Friendly(Recipient::HostilePet { owner, generation }) => (4, owner, generation),
    }
}
pub(crate) fn key_order(key: Key) -> (u8, u32, u32, u64) {
    let (tag, id, generation) = target_order(key.target);
    (tag, id, generation, key.epoch)
}
fn target_bounds(targets: impl Iterator<Item = Target>) -> Result<(), String> {
    let mut native = 0;
    let mut player_pet = 0;
    let mut hostile_pet = 0;
    let mut all = Vec::new();
    for target in targets {
        Key { target, epoch: 1 }.validate()?;
        if all.contains(&target) {
            return Err("Duplicate PFD target".into());
        }
        all.push(target);
        match target {
            Target::Enemy(_) => native += 1,
            Target::Friendly(Recipient::PlayerPet { .. }) => player_pet += 1,
            Target::Friendly(Recipient::HostilePet { .. }) => hostile_pet += 1,
            _ => {}
        }
    }
    if native > 128 || player_pet > 1 || hostile_pet > 1 || all.len() > TOTAL_CAPACITY {
        return Err("PFD actual typed target capacity exceeded".into());
    }
    Ok(())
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
    pub fn encode(&self, legacy: &Field) -> Result<Vec<u8>, String> {
        legacy.expanded(self).validate()?;
        self.store
            .encode(RECORD_SIZE, MAGIC, identity(), ROW_SIZE, encode_cell)
    }
    pub fn decode(bytes: &[u8], legacy: &Field) -> Result<Self, String> {
        let out = Self {
            store: Store::parse(bytes, RECORD_SIZE, MAGIC, identity(), ROW_SIZE, decode_cell)?,
        };
        if out.encode(legacy)?.as_slice() != bytes {
            return Err("Noncanonical PFD overflow rows".into());
        }
        Ok(out)
    }
}
/// The legacy parser is private. An overflow-referencing actor receipt becomes
/// observable only after complete lookup validation and both canonical codecs.
pub fn decode(legacy_bytes: &[u8], overflow_bytes: &[u8]) -> Result<(Field, Overflow), String> {
    let legacy = Field::parse_fields(legacy_bytes)?;
    let overflow = Overflow::decode(overflow_bytes, &legacy)?;
    legacy.expanded(&overflow).validate()?;
    if legacy.encode().as_slice() != legacy_bytes {
        return Err("PFD noncanonical reserved bytes".into());
    }
    Ok((legacy, overflow))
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
    pub fn world(&self) -> (u64, u64) {
        (self.legacy.scene, self.legacy.population)
    }
    pub fn cells(&self) -> impl Iterator<Item = &Cell> + '_ {
        self.legacy
            .cells
            .iter()
            .filter(|c| c.key.is_some())
            .chain(self.overflow.store.data.cells.iter())
    }
    pub fn key(&self, target: Target) -> Option<Key> {
        self.cells()
            .filter_map(|c| c.key)
            .find(|k| k.target == target)
    }
    pub fn find(&self, key: Key) -> Option<&Cell> {
        self.cells().find(|c| c.key == Some(key))
    }
    pub fn pinned(&self, key: Key) -> bool {
        self.legacy.pinned(key)
    }
    pub fn validate(&self) -> Result<(), String> {
        if !self.overflow.used() {
            self.overflow.store.validate(self.world(), |c| c.key)?;
            return self.legacy.validate();
        }
        if !self.adopted() {
            return Err("PFD overflow requires existing policy adoption".into());
        }
        self.overflow.store.validate(self.world(), |c| c.key)?;
        let cells = self
            .legacy
            .cells
            .iter()
            .copied()
            .chain(self.overflow.store.data.cells.iter().copied())
            .collect::<Vec<_>>();
        self.legacy.validate_with_cells(&cells)?;
        target_bounds(self.cells().filter_map(|c| c.key.map(|k| k.target)))
    }
    /// Caller supplies the authenticated native/friendly/PET current census.
    /// This view cannot prove actual HP, learned assembly or earned permission.
    pub fn validate_context(&self, world: (u64, u64), targets: &[Target]) -> Result<(), String> {
        self.validate()?;
        target_bounds(targets.iter().copied())?;
        if self.world() != world
            || self
                .cells()
                .filter_map(|c| c.key)
                .any(|k| !targets.contains(&k.target))
        {
            return Err("PFD key lacks its actual current world/recipient".into());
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
        change: impl FnOnce(&mut Field, &mut Overflow) -> Result<T, String>,
    ) -> Result<T, String> {
        self.view().validate()?;
        let mut legacy = *self.legacy;
        let mut overflow = self.overflow.clone();
        let out = change(&mut legacy, &mut overflow)?;
        legacy.expanded(&overflow).validate()?;
        *self.legacy = legacy;
        *self.overflow = overflow;
        Ok(out)
    }
    pub fn allocate(&mut self, target: Target) -> Result<Key, String> {
        self.transaction(|l, o| {
            if !l.adopted() || l.scene == 0 || l.population == 0 {
                return Err("Bind adopted PFD before target allocation".into());
            }
            if let Some(key) = l.expanded(o).key(target) {
                return Ok(key);
            }
            target_bounds(
                l.expanded(o)
                    .cells()
                    .filter_map(|c| c.key.map(|k| k.target))
                    .chain(std::iter::once(target)),
            )?;
            if l.cells.iter().any(|c| *c == Cell::default()) {
                return l.allocate(target);
            }
            if o.len() >= CAPACITY {
                return Err("PFD target capacity exhausted".into());
            }
            let key = Key {
                target,
                epoch: l.next_epoch,
            };
            key.validate()?;
            let next = l
                .next_epoch
                .checked_add(1)
                .ok_or("PFD encounter epoch exhausted")?;
            o.store.bind((l.scene, l.population))?;
            let cells = &mut Arc::make_mut(&mut o.store.data).cells;
            cells.push(Cell {
                key: Some(key),
                ..Cell::default()
            });
            cells.sort_by_key(|c| key_order(c.key.unwrap()));
            l.next_epoch = next;
            Ok(key)
        })
    }
    pub fn update_cell<T>(
        &mut self,
        key: Key,
        change: impl FnOnce(&mut Cell) -> Result<T, String>,
    ) -> Result<T, String> {
        self.transaction(|l, o| {
            let cell = if let Some(i) = l.cells.iter().position(|c| c.key == Some(key)) {
                &mut l.cells[i]
            } else {
                let i = o
                    .store
                    .data
                    .cells
                    .iter()
                    .position(|c| c.key == Some(key))
                    .ok_or("PFD update lacks allocated lifetime")?;
                &mut Arc::make_mut(&mut o.store.data).cells[i]
            };
            let out = change(cell)?;
            if cell.key != Some(key) {
                return Err("PFD cell update cannot replace its lifetime".into());
            }
            Ok(out)
        })
    }
    /// Own-channel pin checking only. Runtime retirement must use retire_target
    /// below so PCT/PTK pending work participates in the same transaction.
    pub fn remove(&mut self, key: Key) -> Result<bool, String> {
        self.transaction(|l, o| {
            if l.pinned(key) {
                return Err("PFD target is pinned by paid work".into());
            }
            if l.find(key).is_some() {
                return Ok(l.remove(key));
            }
            let Some(i) = o.store.data.cells.iter().position(|c| c.key == Some(key)) else {
                return Ok(false);
            };
            Arc::make_mut(&mut o.store.data).cells.remove(i);
            l.player.forget(key);
            l.hostile.forget(key);
            Ok(true)
        })
    }
    pub fn tick(&mut self) -> Result<(), String> {
        self.transaction(|l, o| {
            l.tick();
            if !o.is_empty() {
                for cell in &mut Arc::make_mut(&mut o.store.data).cells {
                    cell.tick();
                }
            }
            Ok(())
        })
    }
    pub fn arrive(&mut self) -> Result<(), String> {
        self.transaction(|l, o| {
            l.arrive();
            o.store.arrive();
            Ok(())
        })
    }
}

/// Refuse all active pins before clearing dependants. Explicit cause-specific
/// cancellation belongs to Authority and must run before calling this helper.
pub fn retire_target(
    key: Key,
    pfd: &mut Field,
    pfd_extra: &mut Overflow,
    pct: &mut crate::puppetmaster_circuits::Field,
    pct_extra: &mut crate::puppetmaster_circuits::expanded::Overflow,
    ptk: &mut crate::puppetmaster_toolkit::Field,
    ptk_extra: &mut crate::puppetmaster_toolkit::expanded::Overflow,
) -> Result<bool, String> {
    let mut f = *pfd;
    let mut fx = pfd_extra.clone();
    let mut c = *pct;
    let mut cx = pct_extra.clone();
    let mut t = *ptk;
    let mut tx = ptk_extra.clone();
    {
        let view = f.expanded(&fx);
        view.validate()?;
        c.expanded(&cx).validate(&view)?;
        t.expanded(&tx).validate(&view)?;
        if view.pinned(key) || c.expanded(&cx).pinned(key) || t.expanded(&tx).pinned(key) {
            return Err("PUP target is pinned by paid work".into());
        }
        if view.find(key).is_none() {
            return Ok(false);
        }
        c.expanded_mut(&mut cx).remove(&view, key)?;
        t.expanded_mut(&mut tx).remove(&view, key)?;
    }
    let changed = f.expanded_mut(&mut fx).remove(key)?;
    {
        let view = f.expanded(&fx);
        c.expanded(&cx).validate(&view)?;
        t.expanded(&tx).validate(&view)?;
    }
    *pfd = f;
    *pfd_extra = fx;
    *pct = c;
    *pct_extra = cx;
    *ptk = t;
    *ptk_extra = tx;
    Ok(changed)
}
/// Explicit arrival is the existing no-refund cancellation transition. Used
/// extension headers survive as canonical unbound history, not fresh adoption.
pub fn arrive(
    pfd: &mut Field,
    pfd_extra: &mut Overflow,
    pct: &mut crate::puppetmaster_circuits::Field,
    pct_extra: &mut crate::puppetmaster_circuits::expanded::Overflow,
    ptk: &mut crate::puppetmaster_toolkit::Field,
    ptk_extra: &mut crate::puppetmaster_toolkit::expanded::Overflow,
) -> Result<(), String> {
    let mut f = *pfd;
    let mut fx = pfd_extra.clone();
    let mut c = *pct;
    let mut cx = pct_extra.clone();
    let mut t = *ptk;
    let mut tx = ptk_extra.clone();
    {
        let view = f.expanded(&fx);
        view.validate()?;
        c.expanded_mut(&mut cx).arrive(&view)?;
        t.expanded_mut(&mut tx).arrive(&view)?;
    }
    f.expanded_mut(&mut fx).arrive()?;
    {
        let view = f.expanded(&fx);
        c.expanded(&cx).validate(&view)?;
        t.expanded(&tx).validate(&view)?;
    }
    *pfd = f;
    *pfd_extra = fx;
    *pct = c;
    *pct_extra = cx;
    *ptk = t;
    *ptk_extra = tx;
    Ok(())
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use crate::{puppetmaster_circuits as pct, puppetmaster_toolkit as ptk};
    pub const WORLD: (u64, u64) = (11, 22);
    #[derive(Clone)]
    pub struct Rig {
        pub f: Field,
        pub fx: Overflow,
        pub c: pct::Field,
        pub cx: pct::expanded::Overflow,
        pub t: ptk::Field,
        pub tx: ptk::expanded::Overflow,
        pub pet: pets::State,
        pub hostile: pets::State,
        pub assembly: u64,
    }
    pub fn catalog_ids() -> Vec<u32> {
        let mut ids = include_str!("../../content/campaign/enemies.txt")
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                if words.next()? != "spawn" {
                    return None;
                }
                words.next()?;
                u32::from_str_radix(words.next()?.strip_prefix("0x")?, 16).ok()
            })
            .collect::<Vec<_>>();
        ids.sort_unstable();
        ids.dedup();
        assert!(ids.len() > 128);
        for id in &ids[..129] {
            crate::enemies::builtin().unwrap().actor(*id).unwrap();
        }
        ids
    }
    impl Rig {
        /// Analytical prior assembly/levels, not earned PUP admission or proof
        /// of a loaded137-target encounter. PET payment primitives are real.
        pub fn new() -> Self {
            let assembly_state = crate::puppetmaster::State::default();
            let assembly = assembly_state.assembly();
            let profile =
                crate::puppetmaster::profile(assembly_state.head(), assembly_state.frame());
            let mut pet = pets::State::default();
            pet.admit(
                pets::Admission::called(pets::Owner::Player, profile, 75, WORLD.0, WORLD.1)
                    .unwrap(),
            )
            .unwrap();
            assert!(pet.place(WORLD.0, WORLD.1, glam::Vec3::ZERO, 0.));
            let mut hostile = pets::State::default();
            hostile
                .admit(
                    pets::Admission::called(
                        pets::Owner::Hostile(catalog_ids()[0]),
                        profile,
                        75,
                        WORLD.0,
                        WORLD.1,
                    )
                    .unwrap(),
                )
                .unwrap();
            assert!(hostile.place(WORLD.0, WORLD.1, glam::Vec3::X * 2., 0.));
            let mut f = Field::default();
            f.adopt();
            f.scene = WORLD.0;
            f.population = WORLD.1;
            f.player.bind(pet, assembly);
            f.hostile.bind(hostile, assembly);
            let mut c = pct::Field::default();
            c.adopt();
            c.scene = WORLD.0;
            c.population = WORLD.1;
            c.player.bind(pet, assembly, 0);
            c.hostile.bind(hostile, assembly, 0);
            let mut t = ptk::Field::default();
            t.adopt();
            t.player.bind(pet, assembly, 0);
            t.hostile.bind(hostile, assembly, 0);
            Self {
                f,
                fx: Overflow::default(),
                c,
                cx: pct::expanded::Overflow::default(),
                t,
                tx: ptk::expanded::Overflow::default(),
                pet,
                hostile,
                assembly,
            }
        }
        pub fn native(&mut self, n: usize) -> Vec<Key> {
            catalog_ids()[..n]
                .iter()
                .map(|id| {
                    self.f
                        .expanded_mut(&mut self.fx)
                        .allocate(Target::Enemy(*id))
                        .unwrap()
                })
                .collect()
        }
        pub fn targets(&self) -> Vec<Target> {
            catalog_ids()[..128]
                .iter()
                .copied()
                .map(Target::Enemy)
                .chain(std::iter::once(Target::Friendly(Recipient::Player)))
                .chain(
                    crate::party::Member::ALL
                        .into_iter()
                        .map(|m| Target::Friendly(Recipient::Companion(m))),
                )
                .chain([
                    Target::Friendly(self.pet.recipient().unwrap()),
                    Target::Friendly(self.hostile.recipient().unwrap()),
                ])
                .collect()
        }
        pub fn validate(&self) {
            let pfd = self.f.expanded(&self.fx);
            pfd.validate().unwrap();
            self.c.expanded(&self.cx).validate(&pfd).unwrap();
            self.t.expanded(&self.tx).validate(&pfd).unwrap();
        }
        pub fn bytes(&self) -> Vec<Vec<u8>> {
            let pfd = self.f.expanded(&self.fx);
            vec![
                self.f.encode().to_vec(),
                self.fx.encode(&self.f).unwrap(),
                self.c.encode().to_vec(),
                self.cx.encode(&self.c, &pfd).unwrap(),
                self.t.encode().to_vec(),
                self.tx.encode(&self.t, &pfd).unwrap(),
                self.pet.encode().to_vec(),
                self.hostile.encode().to_vec(),
            ]
        }
        pub fn cold(&self) -> Self {
            let (f, fx) = decode(&self.f.encode(), &self.fx.encode(&self.f).unwrap()).unwrap();
            let pfd = f.expanded(&fx);
            let c = pct::Field::decode(&self.c.encode()).unwrap();
            let cx =
                pct::expanded::Overflow::decode(&self.cx.encode(&self.c, &pfd).unwrap(), &c, &pfd)
                    .unwrap();
            let t = ptk::Field::decode(&self.t.encode()).unwrap();
            let tx =
                ptk::expanded::Overflow::decode(&self.tx.encode(&self.t, &pfd).unwrap(), &t, &pfd)
                    .unwrap();
            Self {
                f,
                fx,
                c,
                cx,
                t,
                tx,
                pet: pets::State::decode(&self.pet.encode()).unwrap(),
                hostile: pets::State::decode(&self.hostile.encode()).unwrap(),
                assembly: self.assembly,
            }
        }
        pub fn retire(&mut self, key: Key) -> Result<bool, String> {
            retire_target(
                key,
                &mut self.f,
                &mut self.fx,
                &mut self.c,
                &mut self.cx,
                &mut self.t,
                &mut self.tx,
            )
        }
        pub fn arrive(&mut self) -> Result<(), String> {
            arrive(
                &mut self.f,
                &mut self.fx,
                &mut self.c,
                &mut self.cx,
                &mut self.t,
                &mut self.tx,
            )
        }
        pub fn fill_dependants(&mut self, keys: &[Key]) {
            for key in keys {
                let pfd = self.f.expanded(&self.fx);
                self.c
                    .expanded_mut(&mut self.cx)
                    .ensure_cell(&pfd, *key)
                    .unwrap();
                self.t
                    .expanded_mut(&mut self.tx)
                    .set_effect(&pfd, *key, ptk::EffectKind::EvasionDown, 20, 600)
                    .unwrap();
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;
    use crate::{puppetmaster_circuits as pct, puppetmaster_toolkit as ptk, spellbook::Spell};
    #[test]
    fn pup_expanded_137_typed_capacity_single_allocator_cow_and_lane_holes() {
        let mut rig = Rig::new();
        let before_rng = (
            rig.c.player.rng,
            rig.c.hostile.rng,
            rig.c.accuracy_rng(),
            rig.t.player.conserve_rng,
            rig.t.player.skill_rng,
            rig.t.resistance_rng(),
        );
        let targets = rig.targets();
        assert_eq!(targets.len(), 137);
        let keys = targets
            .iter()
            .map(|target| rig.f.expanded_mut(&mut rig.fx).allocate(*target).unwrap())
            .collect::<Vec<_>>();
        rig.fill_dependants(&keys);
        rig.validate();
        assert_eq!((rig.fx.len(), rig.cx.len(), rig.tx.len()), (105, 105, 105));
        assert_eq!(rig.f.next_epoch, 138);
        rig.f
            .expanded(&rig.fx)
            .validate_context(WORLD, &targets)
            .unwrap();
        assert_eq!(
            (
                rig.c.player.rng,
                rig.c.hostile.rng,
                rig.c.accuracy_rng(),
                rig.t.player.conserve_rng,
                rig.t.player.skill_rng,
                rig.t.resistance_rng()
            ),
            before_rng
        );
        let bytes = rig.bytes();
        assert!(rig
            .f
            .expanded_mut(&mut rig.fx)
            .allocate(Target::Enemy(catalog_ids()[128]))
            .is_err());
        assert!(rig
            .f
            .expanded_mut(&mut rig.fx)
            .allocate(Target::Friendly(Recipient::PlayerPet {
                generation: rig.pet.generation() + 1
            }))
            .is_err());
        assert_eq!(rig.bytes(), bytes);
        assert_eq!(rig.cold().bytes(), bytes);
        let original = rig.clone();
        assert!(Arc::ptr_eq(&rig.fx.store.data, &original.fx.store.data));
        assert!(rig.retire(keys[0]).unwrap());
        assert_eq!(
            rig.f
                .expanded_mut(&mut rig.fx)
                .allocate(keys[32].target)
                .unwrap(),
            keys[32]
        );
        rig.fill_dependants(&[keys[32]]);
        assert_eq!(
            (rig.fx.len(), rig.cx.len(), rig.tx.len()),
            (105, 105, 105),
            "existing overflow lives do not migrate into holes"
        );
        assert!(rig.retire(keys[32]).unwrap());
        assert!(!Arc::ptr_eq(&rig.fx.store.data, &original.fx.store.data));
        assert_eq!(original.bytes(), bytes);
        let replacement = rig
            .f
            .expanded_mut(&mut rig.fx)
            .allocate(keys[32].target)
            .unwrap();
        assert!(replacement.epoch > keys[32].epoch);
        assert!(
            rig.f.find(replacement).is_some(),
            "a new life may use the legacy hole"
        );
    }
    #[test]
    fn pup_expanded_actual_paid_ws_overflow_pending_combined_cold_and_retirement() {
        let mut rig = Rig::new();
        let key = rig.native(33)[32];
        rig.fill_dependants(&[key]);
        let ws = catalog::WEAPON_SKILLS[0];
        assert_eq!(rig.pet.grant_tp(1000), 1000);
        let before_mp = rig.pet.mp();
        assert!(rig
            .pet
            .begin_action(ws.action, key.target, ws.windup, ws.recovery, 0, 1000));
        rig.f.player.pending = Some(Receipt {
            action: ws.action,
            key,
            generation: rig.pet.generation(),
            scene: WORLD.0,
            population: WORLD.1,
            assembly: rig.assembly,
            mp: 0,
            tp: 1000,
            fire: 0,
            optic: 1,
        });
        rig.f.player.attack_key = Some(key);
        rig.f.player.attack_observed = 30;
        assert!(rig.f.player.pending.unwrap().bound(rig.pet, rig.assembly));
        for _ in 0..17 {
            rig.pet.tick();
            rig.f.expanded_mut(&mut rig.fx).tick().unwrap();
        }
        let pending = rig.pet.pending().unwrap();
        assert_eq!(
            (pending.paid_tp, rig.pet.tp(), rig.pet.mp()),
            (1000, 0, before_mp)
        );
        let bytes = rig.bytes();
        assert!(
            Field::decode(&rig.f.encode()).is_err(),
            "old decoder must still refuse missing legacy target cells"
        );
        assert!(decode(&rig.f.encode(), &vec![0; RECORD_SIZE]).is_err());
        let mut cold = rig.cold();
        assert_eq!(cold.bytes(), bytes);
        assert!(rig.retire(key).is_err());
        assert_eq!(rig.bytes(), bytes);
        for _ in 17..ws.windup {
            rig.pet.tick();
            cold.pet.tick();
            rig.f.expanded_mut(&mut rig.fx).tick().unwrap();
            cold.f.expanded_mut(&mut cold.fx).tick().unwrap();
        }
        assert_eq!(rig.bytes(), cold.bytes());
        assert_eq!(rig.pet.take_ready_action().unwrap().paid_tp, 1000);
        rig.f.player.pending = None;
        assert!(rig.retire(key).unwrap());
        assert_eq!(rig.f.player.attack_key, None);
        assert_eq!(rig.pet.tp(), 0);
        assert_eq!(rig.pet.mp(), before_mp);
        assert!(rig.pet.recovery() > 0);
        rig.validate();
    }
    #[test]
    fn pup_expanded_closure_identity_historical_source_and_counter_rollback() {
        let mut rig = Rig::new();
        let keys = rig.native(34);
        rig.fill_dependants(&keys);
        let before = rig.bytes();
        assert!(rig
            .f
            .expanded_mut(&mut rig.fx)
            .update_cell(keys[32], |c| {
                c.key = Some(Key {
                    target: keys[33].target,
                    epoch: keys[32].epoch,
                });
                Ok(())
            })
            .is_err());
        {
            let pfd = rig.f.expanded(&rig.fx);
            assert!(rig
                .c
                .expanded_mut(&mut rig.cx)
                .update_cell(&pfd, keys[32], |c| {
                    c.key = Some(keys[33]);
                    Ok(())
                })
                .is_err());
            assert!(rig
                .t
                .expanded_mut(&mut rig.tx)
                .update_cell(&pfd, keys[32], |c| {
                    c.key = Some(keys[33]);
                    Ok(())
                })
                .is_err());
        }
        assert_eq!(rig.bytes(), before);
        rig.f
            .expanded_mut(&mut rig.fx)
            .update_cell(keys[32], |c| {
                c.previous = Some(WsToken::Master(Id::RagingFists));
                c.properties = catalog::properties(c.previous.unwrap())?;
                c.source = Some(keys[0]);
                c.steps = 1;
                c.close_remaining = 600;
                c.last_event = 17;
                Ok(())
            })
            .unwrap();
        assert!(
            rig.retire(keys[0]).unwrap(),
            "historical source is not an active pin"
        );
        rig.validate();
        for _ in 0..17 {
            rig.f.expanded_mut(&mut rig.fx).tick().unwrap();
        }
        let opening = rig.f.expanded(&rig.fx).find(keys[32]).copied().unwrap();
        assert_eq!(
            (
                opening.close_age,
                opening.close_remaining,
                opening.last_event
            ),
            (17, 583, 17)
        );
        assert_eq!(opening.source, Some(keys[0]));
        assert_eq!(rig.cold().bytes(), rig.bytes());
        let mut invalid = rig.fx.clone();
        Arc::make_mut(&mut invalid.store.data).cells[0].source = Some(Key {
            epoch: keys[33].epoch,
            ..keys[0]
        });
        assert!(rig.f.expanded(&invalid).validate().is_err());
        rig.f.next_epoch = u64::MAX;
        let before = rig.bytes();
        assert!(rig
            .f
            .expanded_mut(&mut rig.fx)
            .allocate(Target::Enemy(catalog_ids()[34]))
            .is_err());
        assert_eq!(rig.bytes(), before);
    }
    #[test]
    fn pup_expanded_strict_codecs_reject_cross_lane_keys_world_and_reserved_data() {
        let mut rig = Rig::new();
        let keys = rig.native(34);
        rig.fill_dependants(&keys);
        let fbytes = rig.fx.encode(&rig.f).unwrap();
        assert_eq!(fbytes.len(), RECORD_SIZE);
        for offset in [13, 42, 63, 64 + 105 * ROW_SIZE - 1] {
            let mut bad = fbytes.clone();
            bad[offset] ^= 1;
            assert!(Overflow::decode(&bad, &rig.f).is_err());
        }
        let mut duplicate = rig.fx.clone();
        Arc::make_mut(&mut duplicate.store.data).cells[0].key = Some(keys[0]);
        assert!(rig.f.expanded(&duplicate).validate().is_err());
        let mut bad = fbytes.clone();
        bad[24..32].copy_from_slice(&12u64.to_le_bytes());
        assert!(Overflow::decode(&bad, &rig.f).is_err());
        assert!(decode(&rig.f.encode(), &fbytes[..fbytes.len() - 1]).is_err());
        let pfd = rig.f.expanded(&rig.fx);
        for (bytes, kind) in [
            (rig.cx.encode(&rig.c, &pfd).unwrap(), 0),
            (rig.tx.encode(&rig.t, &pfd).unwrap(), 1),
        ] {
            for offset in [13, 42, 63, bytes.len() - 1] {
                let mut bad = bytes.clone();
                bad[offset] ^= 1;
                if kind == 0 {
                    assert!(pct::expanded::Overflow::decode(&bad, &rig.c, &pfd).is_err());
                } else {
                    assert!(ptk::expanded::Overflow::decode(&bad, &rig.t, &pfd).is_err());
                }
            }
        }
        let stale = Key {
            epoch: rig.f.next_epoch,
            ..keys[32]
        };
        let before = rig.bytes();
        assert!(rig
            .c
            .expanded_mut(&mut rig.cx)
            .ensure_cell(&pfd, stale)
            .is_err());
        assert!(rig
            .t
            .expanded_mut(&mut rig.tx)
            .set_effect(&pfd, stale, ptk::EffectKind::EvasionDown, 20, 600)
            .is_err());
        assert_eq!(rig.bytes(), before);
    }
    #[test]
    fn pup_expanded_old_prefix_parity_windows_statuses_periodic_and_rng_tick_once() {
        let mut rig = Rig::new();
        let key = rig.native(1)[0];
        let source = rig
            .f
            .expanded_mut(&mut rig.fx)
            .allocate(Target::Friendly(Recipient::Player))
            .unwrap();
        rig.f
            .expanded_mut(&mut rig.fx)
            .update_cell(key, |c| {
                c.previous = Some(WsToken::Master(Id::RagingFists));
                c.properties = catalog::properties(c.previous.unwrap())?;
                c.source = Some(source);
                c.close_remaining = 600;
                c.steps = 1;
                Ok(())
            })
            .unwrap();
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
            rig.t
                .expanded_mut(&mut rig.tx)
                .set_periodic(&pfd, key, Spell::Regen, 3600)
                .unwrap();
            rig.t
                .expanded_mut(&mut rig.tx)
                .set_periodic(&pfd, source, Spell::Bio, 3600)
                .unwrap();
        }
        assert!(rig.pet.pay_hp_cost(100));
        rig.c.player.pulse = Some(pct::Pulse::new(100).unwrap());
        let budget = rig.c.player.pulse;
        rig.f.player.decision_clock = 120;
        rig.c.player.clocks[0] = 100;
        rig.t.player.cadence = 100;
        let (mut f, mut c, mut t) = (rig.f, rig.c, rig.t);
        for _ in 0..181 {
            f.tick();
            rig.f.expanded_mut(&mut rig.fx).tick().unwrap();
            c.tick();
            let pulses = t.tick();
            let pfd = rig.f.expanded(&rig.fx);
            rig.c.expanded_mut(&mut rig.cx).tick(&pfd).unwrap();
            assert_eq!(rig.t.expanded_mut(&mut rig.tx).tick(&pfd).unwrap(), pulses);
            assert_eq!(
                (rig.f.encode(), rig.c.encode(), rig.t.encode()),
                (f.encode(), c.encode(), t.encode())
            );
        }
        let opening = rig.f.expanded(&rig.fx).find(key).copied().unwrap();
        assert_eq!((opening.close_age, opening.close_remaining), (181, 419));
        let status = rig.c.expanded(&rig.cx).find(key).copied().unwrap();
        assert_eq!(
            (
                status.flash_remaining,
                status.slow_remaining,
                status.stun_remaining
            ),
            (119, 419, 0)
        );
        assert_eq!(
            rig.t
                .expanded(&rig.tx)
                .periodic(key, Spell::Regen)
                .unwrap()
                .phase,
            179
        );
        assert_eq!(
            rig.c.player.pulse, budget,
            "converter budget is advanced by its separate actual consumer"
        );
        for chance in [0, 50, 100] {
            let pfd = rig.f.expanded(&rig.fx);
            assert_eq!(
                rig.c
                    .expanded_mut(&mut rig.cx)
                    .roll_accuracy(&pfd, chance)
                    .unwrap(),
                c.roll_accuracy(chance)
            );
            assert_eq!(
                rig.t
                    .expanded_mut(&mut rig.tx)
                    .roll_resist(&pfd, chance)
                    .unwrap(),
                t.roll_resist(chance)
            );
            assert_eq!(rig.t.player.roll_skill(chance), t.player.roll_skill(chance));
        }
        assert_eq!((rig.c.encode(), rig.t.encode()), (c.encode(), t.encode()));
        assert!(!rig.fx.used() && !rig.cx.used() && !rig.tx.used());
    }
    #[test]
    fn pup_expanded_arrival_preserves_paid_streams_and_canonical_unbound_used_empty() {
        let mut rig = Rig::new();
        let keys = rig.native(33);
        rig.fill_dependants(&keys);
        rig.f.player.decision_clock = 73;
        rig.c.player.clocks[0] = 99;
        rig.t.player.cadence = 88;
        rig.c.roll_accuracy(50);
        rig.t.roll_resist(50);
        rig.t.player.roll_skill(50);
        let (mut old_f, mut old_c, mut old_t) = (rig.f, rig.c, rig.t);
        old_f.arrive();
        old_c.arrive();
        old_t.arrive();
        let next = rig.f.next_epoch;
        rig.arrive().unwrap();
        assert_eq!(
            (rig.f.encode(), rig.c.encode(), rig.t.encode()),
            (old_f.encode(), old_c.encode(), old_t.encode())
        );
        assert_eq!(rig.f.next_epoch, next);
        assert_eq!(
            (rig.fx.world(), rig.cx.world(), rig.tx.world()),
            (Some((0, 0)), Some((0, 0)), Some((0, 0)))
        );
        assert!(rig.fx.is_empty() && rig.cx.is_empty() && rig.tx.is_empty());
        assert_eq!(rig.cold().bytes(), rig.bytes());
        rig.f.scene = 31;
        rig.f.population = 41;
        rig.c.scene = 31;
        rig.c.population = 41;
        for id in catalog_ids()[..33].iter().copied() {
            rig.f
                .expanded_mut(&mut rig.fx)
                .allocate(Target::Enemy(id))
                .unwrap();
        }
        assert_eq!(rig.fx.world(), Some((31, 41)));
        assert!(rig.f.next_epoch > next);
    }
}
