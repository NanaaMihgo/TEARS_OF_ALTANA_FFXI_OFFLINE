//! Separate, opt-in PFD state. No resources, randomness or ownership are created
//! by decoding, observation allocation, arrival or policy adoption.
use crate::{
    pets::{self, Recipient, Target},
    puppetmaster_feedback_catalog as catalog,
    skillchains::Chain,
    weapon_skills::Id,
};
pub const RECORD_SIZE: usize = 4096;

pub mod expanded;
pub const SOURCE: &str = catalog::SOURCE;
pub const CELL_COUNT: usize = 32;
pub fn identity() -> u64 {
    catalog::identity()
}
pub fn validate_definition() -> Result<(), String> {
    catalog::validate_definition()?;
    Field::default().validate()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitOutcome {
    Miss,
    Defended,
    Absorbed,
    Positive,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DamageOutcome {
    pub actual: u16,
    pub intercepted: bool,
    pub absorbed: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Properties(pub [Option<Chain>; 3]);
impl Properties {
    pub const fn empty() -> Self {
        Self([None; 3])
    }
    pub const fn new(values: [Option<Chain>; 3]) -> Self {
        Self(values)
    }
    pub const fn one(chain: Chain) -> Self {
        Self([Some(chain), None, None])
    }
    pub fn iter(self) -> impl Iterator<Item = Chain> {
        self.0.into_iter().flatten()
    }
    pub fn is_empty(self) -> bool {
        self.0 == [None; 3]
    }
    pub fn validate(self) -> Result<(), String> {
        let mut ended = false;
        for (i, p) in self.0.into_iter().enumerate() {
            if let Some(p) = p {
                if ended || self.0[..i].contains(&Some(p)) {
                    return Err("PFD properties are not a unique compact prefix".into());
                }
            } else {
                ended = true;
            }
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub target: Target,
    pub epoch: u64,
}
impl Key {
    pub fn validate(self) -> Result<(), String> {
        let valid = match self.target {
            Target::Enemy(id) => id > 0,
            Target::Friendly(Recipient::Player | Recipient::Companion(_)) => true,
            Target::Friendly(Recipient::PlayerPet { generation }) => generation > 0,
            Target::Friendly(Recipient::HostilePet { owner, generation }) => {
                owner > 0 && generation > 0
            }
        };
        if self.epoch == 0 || !valid {
            Err("Invalid PFD target lifetime key".into())
        } else {
            Ok(())
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WsToken {
    Master(Id),
    Automaton(u16),
    Chain(Chain),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub key: Option<Key>,
    pub previous: Option<WsToken>,
    pub properties: Properties,
    pub close_age: u16,
    pub close_remaining: u16,
    pub burst: Option<Chain>,
    pub burst_remaining: u16,
    pub steps: u8,
    pub last_event: u64,
    pub source: Option<Key>,
}
impl Cell {
    pub fn tick(&mut self) {
        if self.close_remaining > 0 {
            self.close_age = self.close_age.saturating_add(1).min(catalog::CLOSE_WINDOW);
            self.close_remaining -= 1;
        }
        if self.close_remaining == 0 {
            self.previous = None;
            self.properties = Properties::default();
            self.close_age = 0;
            self.steps = 0;
            self.source = None;
        }
        self.burst_remaining = self.burst_remaining.saturating_sub(1);
        if self.burst_remaining == 0 {
            self.burst = None;
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub action: u16,
    pub key: Key,
    pub generation: u32,
    pub scene: u64,
    pub population: u64,
    pub assembly: u64,
    pub mp: u16,
    pub tp: u16,
    pub fire: u8,
    pub optic: u8,
}
impl Receipt {
    pub fn bound(self, pet: pets::State, assembly: u64) -> bool {
        self.generation == pet.generation()
            && self.scene == pet.scene()
            && self.population == pet.population()
            && self.assembly == assembly
    }
    pub fn validate(self) -> Result<(), String> {
        self.key.validate()?;
        if catalog::ws(self.action).is_none()
            || self.generation == 0
            || self.scene == 0
            || self.population == 0
            || self.assembly == 0
            || self.mp != 0
            || !(1000..=3000).contains(&self.tp)
            || self.fire > 3
            || !(1..=2).contains(&self.optic)
        {
            return Err("Invalid PFD paid WS receipt".into());
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Channel {
    pub action: u16,
    pub key: Key,
}
impl Channel {
    pub fn validate(self) -> Result<(), String> {
        self.key.validate()?;
        // PAX owns the real self-trigger payment; PFD additionally pins its
        // target lifetime, just as it does for an ordinary legacy channel.
        let triggered = matches!(
            self.action,
            crate::puppetmaster_effects::REPLICATOR | crate::puppetmaster_triggers::REACTIVE_SHIELD
        );
        if (!triggered && crate::puppetmaster::Action::decode(self.action).is_none())
            || catalog::ws(self.action).is_some()
        {
            return Err("Invalid PFD paid legacy channel".into());
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Actor {
    pub generation: u32,
    pub scene: u64,
    pub population: u64,
    pub assembly: u64,
    pub decision_clock: u16,
    pub attack_key: Option<Key>,
    pub defense_key: Option<Key>,
    pub attack_observed: u16,
    pub defense_observed: u16,
    pub attack_feedback: [u16; 4],
    pub defense_feedback: [u16; 4],
    pub pending: Option<Receipt>,
    pub channel: Option<Channel>,
}
impl Actor {
    pub fn bound(self, pet: pets::State, assembly: u64) -> bool {
        self.generation == pet.generation()
            && self.scene == pet.scene()
            && self.population == pet.population()
            && self.assembly == assembly
    }
    pub fn bind(&mut self, pet: pets::State, assembly: u64) {
        if self.generation == pet.generation()
            && self.assembly == assembly
            && self.scene == 0
            && self.population == 0
        {
            self.scene = pet.scene();
            self.population = pet.population();
        } else if !self.bound(pet, assembly) {
            *self = Self {
                generation: pet.generation(),
                scene: pet.scene(),
                population: pet.population(),
                assembly,
                ..Self::default()
            };
        }
    }
    fn forget(&mut self, key: Key) {
        if self.attack_key == Some(key) {
            self.attack_key = None;
            self.attack_observed = 0;
            self.attack_feedback = [0; 4];
        }
        if self.defense_key == Some(key) {
            self.defense_key = None;
            self.defense_observed = 0;
            self.defense_feedback = [0; 4];
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    adopted: bool,
    pub scene: u64,
    pub population: u64,
    pub next_epoch: u64,
    pub discovered: u16,
    pub player: Actor,
    pub hostile: Actor,
    pub cells: [Cell; CELL_COUNT],
}
impl Field {
    pub fn used(self) -> bool {
        self.adopted
    }
    pub fn adopted(self) -> bool {
        self.adopted
    }
    pub fn adopt(&mut self) -> bool {
        if self.adopted {
            false
        } else {
            self.adopted = true;
            self.next_epoch = 1;
            true
        }
    }
    pub fn key(&self, target: Target) -> Option<Key> {
        self.cells
            .iter()
            .filter_map(|c| c.key)
            .find(|k| k.target == target)
    }
    pub fn find(&self, key: Key) -> Option<&Cell> {
        self.cells.iter().find(|c| c.key == Some(key))
    }
    pub fn find_mut(&mut self, key: Key) -> Option<&mut Cell> {
        self.cells.iter_mut().find(|c| c.key == Some(key))
    }
    pub fn allocate(&mut self, target: Target) -> Result<Key, String> {
        if !self.adopted || self.scene == 0 || self.population == 0 {
            return Err("Bind the adopted PFD encounter before allocation".into());
        }
        if let Some(key) = self.key(target) {
            return Ok(key);
        }
        let key = Key {
            target,
            epoch: self.next_epoch,
        };
        key.validate()?;
        let next = self
            .next_epoch
            .checked_add(1)
            .ok_or("PFD encounter epoch exhausted")?;
        let empty = self
            .cells
            .iter_mut()
            .find(|c| **c == Cell::default())
            .ok_or("PFD encounter table full; no active window may be evicted")?;
        *empty = Cell {
            key: Some(key),
            ..Cell::default()
        };
        self.next_epoch = next;
        Ok(key)
    }
    pub fn pinned(&self, key: Key) -> bool {
        [self.player, self.hostile].into_iter().any(|a| {
            a.pending.is_some_and(|r| r.key == key) || a.channel.is_some_and(|c| c.key == key)
        })
    }
    pub fn remove(&mut self, key: Key) -> bool {
        if self.pinned(key) {
            return false;
        }
        let Some(cell) = self.find_mut(key) else {
            return false;
        };
        *cell = Cell::default();
        self.player.forget(key);
        self.hostile.forget(key);
        true
    }
    pub fn tick(&mut self) {
        if !self.adopted {
            return;
        }
        self.player.decision_clock = self.player.decision_clock.saturating_sub(1);
        self.hostile.decision_clock = self.hostile.decision_clock.saturating_sub(1);
        for cell in &mut self.cells {
            cell.tick();
        }
    }
    pub fn arrive(&mut self) {
        self.scene = 0;
        self.population = 0;
        self.cells = [Cell::default(); CELL_COUNT];
        self.player = Actor {
            generation: self.player.generation,
            assembly: self.player.assembly,
            decision_clock: self.player.decision_clock,
            ..Actor::default()
        };
        self.hostile = Actor::default();
    }
    pub fn validate(self) -> Result<(), String> {
        self.validate_with_cells(&self.cells)
    }
    fn validate_with_cells(self, cells: &[Cell]) -> Result<(), String> {
        if !self.adopted {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Unadopted PFD contains runtime".into())
            };
        }
        if self.next_epoch == 0
            || (self.scene == 0) != (self.population == 0)
            || self.discovered & !0x3fff != 0
        {
            return Err("Invalid PFD encounter header".into());
        }
        for (i, c) in cells.iter().enumerate() {
            let Some(key) = c.key else {
                if *c != Cell::default() {
                    return Err("Unkeyed PFD cell contains history".into());
                }
                continue;
            };
            key.validate()?;
            c.properties.validate()?;
            if self.scene == 0
                || key.epoch >= self.next_epoch
                || cells[..i]
                    .iter()
                    .filter_map(|p| p.key)
                    .any(|p| p.target == key.target || p.epoch == key.epoch)
                || c.close_age > catalog::CLOSE_WINDOW
                || c.close_remaining > catalog::CLOSE_WINDOW
                || c.burst_remaining > crate::skillchains::MAX_BURST_WINDOW
                || c.steps > 8
                || (c.burst.is_some()) != (c.burst_remaining > 0)
            {
                return Err("Invalid PFD target cell, clock or duplicate lifetime".into());
            }
            if let Some(source) = c.source {
                source.validate()?;
                if cells
                    .iter()
                    .filter_map(|c| c.key)
                    .any(|key| key.epoch == source.epoch && key != source)
                {
                    return Err("PFD historical source conflicts with an allocated lifetime".into());
                }
                if source.epoch >= self.next_epoch {
                    return Err("Unallocated PFD historical source epoch".into());
                }
            }
            if let Some(previous) = c.previous {
                if c.properties != catalog::properties(previous)? || c.source.is_none() {
                    return Err("PFD opening properties/source differ from token".into());
                }
            } else if !c.properties.is_empty()
                || c.close_age != 0
                || c.close_remaining != 0
                || c.steps != 0
                || c.source.is_some()
            {
                return Err("PFD missing opening token".into());
            }
        }
        for a in [self.player, self.hostile] {
            if a.generation == 0 {
                if a != Actor::default() {
                    return Err("Unbound PFD actor contains runtime".into());
                }
                continue;
            }
            if a.assembly == 0
                || (a.scene == 0) != (a.population == 0)
                || a.decision_clock > catalog::DECISION_CLOCK
                || a.attack_observed > catalog::OBSERVATION_CAP
                || a.defense_observed > catalog::OBSERVATION_CAP
                || a.pending.is_some() && a.channel.is_some()
                || a.attack_key.is_none() && (a.attack_observed != 0 || a.attack_feedback != [0; 4])
                || a.defense_key.is_none()
                    && (a.defense_observed != 0 || a.defense_feedback != [0; 4])
                || a.scene == 0
                    && (a.attack_key.is_some()
                        || a.defense_key.is_some()
                        || a.pending.is_some()
                        || a.channel.is_some())
                || a.scene != 0 && (a.scene != self.scene || a.population != self.population)
            {
                return Err("Invalid PFD actor binding, observations or channels".into());
            }
            for key in [
                a.attack_key,
                a.defense_key,
                a.pending.map(|r| r.key),
                a.channel.map(|c| c.key),
            ]
            .into_iter()
            .flatten()
            {
                key.validate()?;
                if !cells.iter().any(|cell| cell.key == Some(key)) {
                    return Err("PFD actor refers to an absent target lifetime".into());
                }
            }
            if let Some(r) = a.pending {
                r.validate()?;
                if (r.generation, r.scene, r.population, r.assembly)
                    != (a.generation, a.scene, a.population, a.assembly)
                {
                    return Err("PFD receipt belongs to another actor binding".into());
                }
            }
            if let Some(c) = a.channel {
                c.validate()?;
            }
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"PFD1");
        b[4] = 1;
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16..24].copy_from_slice(&self.scene.to_le_bytes());
        b[24..32].copy_from_slice(&self.population.to_le_bytes());
        b[32..40].copy_from_slice(&self.next_epoch.to_le_bytes());
        b[40..42].copy_from_slice(&self.discovered.to_le_bytes());
        for (a, start) in [(self.player, 64), (self.hostile, 448)] {
            let mut w = Writer {
                b: &mut b[start..start + 384],
                n: 0,
            };
            w.u32(a.generation);
            w.u64(a.scene);
            w.u64(a.population);
            w.u64(a.assembly);
            w.u16(a.decision_clock);
            w.key(a.attack_key);
            w.key(a.defense_key);
            w.u16(a.attack_observed);
            w.u16(a.defense_observed);
            for n in a.attack_feedback.into_iter().chain(a.defense_feedback) {
                w.u16(n);
            }
            w.u8(u8::from(a.pending.is_some()));
            if let Some(r) = a.pending {
                w.u16(r.action);
                w.required_key(r.key);
                w.u32(r.generation);
                w.u64(r.scene);
                w.u64(r.population);
                w.u64(r.assembly);
                w.u16(r.mp);
                w.u16(r.tp);
                w.u8(r.fire);
                w.u8(r.optic);
            } else {
                w.n += 53;
            }
            w.u8(u8::from(a.channel.is_some()));
            if let Some(c) = a.channel {
                w.u16(c.action);
                w.required_key(c.key);
            }
        }
        for (i, c) in self.cells.into_iter().enumerate() {
            encode_cell(c, &mut b[832 + i * 96..832 + (i + 1) * 96]);
        }
        b
    }
    fn parse_fields(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("PFD record length".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"PFD1" || b[4] != 1 || b[8..16] != identity().to_le_bytes() {
            return Err("PFD header/revision/policy".into());
        }
        let mut f = Self {
            adopted: true,
            ..Self::default()
        };
        let mut r = Reader {
            b: &b[16..42],
            n: 0,
        };
        f.scene = r.u64();
        f.population = r.u64();
        f.next_epoch = r.u64();
        f.discovered = r.u16();
        for (a, start) in [(&mut f.player, 64), (&mut f.hostile, 448)] {
            let mut r = Reader {
                b: &b[start..start + 384],
                n: 0,
            };
            a.generation = r.u32();
            a.scene = r.u64();
            a.population = r.u64();
            a.assembly = r.u64();
            a.decision_clock = r.u16();
            a.attack_key = r.key()?;
            a.defense_key = r.key()?;
            a.attack_observed = r.u16();
            a.defense_observed = r.u16();
            for n in a.attack_feedback.iter_mut().chain(&mut a.defense_feedback) {
                *n = r.u16();
            }
            match r.u8() {
                0 => r.n += 53,
                1 => {
                    a.pending = Some(Receipt {
                        action: r.u16(),
                        key: r.required_key()?,
                        generation: r.u32(),
                        scene: r.u64(),
                        population: r.u64(),
                        assembly: r.u64(),
                        mp: r.u16(),
                        tp: r.u16(),
                        fire: r.u8(),
                        optic: r.u8(),
                    })
                }
                _ => return Err("PFD receipt tag".into()),
            }
            match r.u8() {
                0 => {}
                1 => {
                    a.channel = Some(Channel {
                        action: r.u16(),
                        key: r.required_key()?,
                    })
                }
                _ => return Err("PFD channel tag".into()),
            }
        }
        for (i, c) in f.cells.iter_mut().enumerate() {
            *c = decode_cell(&b[832 + i * 96..832 + (i + 1) * 96])?;
        }
        Ok(f)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let field = Self::parse_fields(b)?;
        field.validate()?;
        if field.encode().as_slice() != b {
            return Err("PFD noncanonical reserved bytes".into());
        }
        Ok(field)
    }
}
fn encode_cell(cell: Cell, bytes: &mut [u8]) {
    let c = cell;
    let mut w = Writer { b: bytes, n: 0 };
    w.key(c.key);
    w.token(c.previous);
    for p in c.properties.0 {
        w.u8(p.map_or(0, |p| p as u8));
    }
    w.u16(c.close_age);
    w.u16(c.close_remaining);
    w.u8(c.burst.map_or(0, |p| p as u8));
    w.u16(c.burst_remaining);
    w.u8(c.steps);
    w.u64(c.last_event);
    w.key(c.source);
}
fn decode_cell(bytes: &[u8]) -> Result<Cell, String> {
    let mut r = Reader { b: bytes, n: 0 };
    let key = r.key()?;
    let previous = r.token()?;
    let mut properties = Properties::default();
    for p in &mut properties.0 {
        *p = r.chain()?;
    }
    Ok(Cell {
        key,
        previous,
        properties,
        close_age: r.u16(),
        close_remaining: r.u16(),
        burst: r.chain()?,
        burst_remaining: r.u16(),
        steps: r.u8(),
        last_event: r.u64(),
        source: r.key()?,
    })
}

struct Writer<'a> {
    b: &'a mut [u8],
    n: usize,
}
impl Writer<'_> {
    fn put(&mut self, v: &[u8]) {
        self.b[self.n..self.n + v.len()].copy_from_slice(v);
        self.n += v.len();
    }
    fn u8(&mut self, v: u8) {
        self.put(&[v]);
    }
    fn u16(&mut self, v: u16) {
        self.put(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.put(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.put(&v.to_le_bytes());
    }
    fn required_key(&mut self, key: Key) {
        let (tag, id, generation) = match key.target {
            Target::Enemy(id) => (0, id, 0),
            Target::Friendly(Recipient::Player) => (1, 0, 0),
            Target::Friendly(Recipient::Companion(m)) => (2, m as u32, 0),
            Target::Friendly(Recipient::PlayerPet { generation }) => (3, 0, generation),
            Target::Friendly(Recipient::HostilePet { owner, generation }) => (4, owner, generation),
        };
        self.u8(tag);
        self.u32(id);
        self.u32(generation);
        self.u64(key.epoch);
    }
    fn key(&mut self, key: Option<Key>) {
        self.u8(u8::from(key.is_some()));
        if let Some(k) = key {
            self.required_key(k);
        } else {
            self.n += 17;
        }
    }
    fn token(&mut self, token: Option<WsToken>) {
        let (tag, id) = match token {
            None => (0, 0),
            Some(WsToken::Master(id)) => (1, id.id()),
            Some(WsToken::Automaton(id)) => (2, id),
            Some(WsToken::Chain(c)) => (3, u16::from(c as u8)),
        };
        self.u8(tag);
        self.u16(id);
    }
}
struct Reader<'a> {
    b: &'a [u8],
    n: usize,
}
impl Reader<'_> {
    fn get<const N: usize>(&mut self) -> [u8; N] {
        let v = self.b[self.n..self.n + N].try_into().unwrap();
        self.n += N;
        v
    }
    fn u8(&mut self) -> u8 {
        self.get::<1>()[0]
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.get())
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.get())
    }
    fn u64(&mut self) -> u64 {
        u64::from_le_bytes(self.get())
    }
    fn chain(&mut self) -> Result<Option<Chain>, String> {
        match self.u8() {
            0 => Ok(None),
            n => Chain::decode(n).map(Some),
        }
    }
    fn required_key(&mut self) -> Result<Key, String> {
        let tag = self.u8();
        let id = self.u32();
        let generation = self.u32();
        let epoch = self.u64();
        let target = match (tag, id, generation) {
            (0, id, 0) if id > 0 => Target::Enemy(id),
            (1, 0, 0) => Target::Friendly(Recipient::Player),
            (2, id, 0) if (1..=6).contains(&id) => Target::Friendly(Recipient::Companion(
                crate::party::Member::decode(id as u8)?,
            )),
            (3, 0, generation) if generation > 0 => {
                Target::Friendly(Recipient::PlayerPet { generation })
            }
            (4, owner, generation) if owner > 0 && generation > 0 => {
                Target::Friendly(Recipient::HostilePet { owner, generation })
            }
            _ => return Err("PFD target encoding".into()),
        };
        let key = Key { target, epoch };
        key.validate()?;
        Ok(key)
    }
    fn key(&mut self) -> Result<Option<Key>, String> {
        match self.u8() {
            0 => {
                self.n += 17;
                Ok(None)
            }
            1 => self.required_key().map(Some),
            _ => Err("PFD key tag".into()),
        }
    }
    fn token(&mut self) -> Result<Option<WsToken>, String> {
        let tag = self.u8();
        let id = self.u16();
        let token = match (tag, id) {
            (0, 0) => return Ok(None),
            (1, id) => WsToken::Master(Id::from_id(id)?),
            (2, id) => WsToken::Automaton(id),
            (3, id) if id <= u16::from(u8::MAX) => WsToken::Chain(Chain::decode(id as u8)?),
            _ => return Err("PFD WS token encoding".into()),
        };
        catalog::properties(token)?;
        Ok(Some(token))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn field() -> Field {
        let mut f = Field::default();
        assert!(f.adopt());
        f.scene = 11;
        f.population = 22;
        f
    }
    #[test]
    fn puppetmaster_feedback_zero_canonical_and_monotonic_adoption() {
        let mut f = Field::default();
        assert_eq!(f.encode(), [0; 4096]);
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        assert!(f.adopt());
        assert_eq!(f.next_epoch, 1);
        assert!(!f.adopt());
        assert_eq!(f.player, Actor::default());
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        for n in [5, 42, 224, 608, 900, 3904, 4095] {
            let mut bytes = f.encode();
            bytes[n] = 1;
            assert!(Field::decode(&bytes).is_err(), "reserved{n}");
        }
    }
    #[test]
    fn puppetmaster_feedback_trigger_channel_roundtrip_rejects_unknown_and_own_ws() {
        for action in [
            crate::puppetmaster_effects::REPLICATOR,
            crate::puppetmaster_triggers::REACTIVE_SHIELD,
        ] {
            let mut f = field();
            let key = f
                .allocate(Target::Friendly(Recipient::PlayerPet { generation: 3 }))
                .unwrap();
            f.player = Actor {
                generation: 3,
                scene: 11,
                population: 22,
                assembly: 33,
                channel: Some(Channel { action, key }),
                ..Actor::default()
            };
            f.validate().unwrap();
            assert_eq!(Field::decode(&f.encode()).unwrap(), f);
            assert!(f.pinned(key));
            for unknown in [399, 443, 469, u16::MAX]
                .into_iter()
                .chain(catalog::WEAPON_SKILLS.map(|w| w.action))
            {
                let mut invalid = f;
                invalid.player.channel.as_mut().unwrap().action = unknown;
                assert!(invalid.validate().is_err(), "channel {unknown}");
                assert!(
                    Field::decode(&invalid.encode()).is_err(),
                    "encoded channel {unknown}"
                );
            }
        }
    }
    #[test]
    fn puppetmaster_feedback_lifetime_pins_historical_sources_and_continue() {
        let mut f = field();
        let target = f.allocate(Target::Enemy(1)).unwrap();
        let source = f.allocate(Target::Friendly(Recipient::Player)).unwrap();
        *f.find_mut(target).unwrap() = Cell {
            key: Some(target),
            previous: Some(WsToken::Master(Id::RagingFists)),
            properties: Properties::one(Chain::Impaction),
            close_remaining: 600,
            steps: 1,
            source: Some(source),
            ..Cell::default()
        };
        assert!(f.remove(source));
        f.validate().unwrap();
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        let replacement = f.allocate(source.target).unwrap();
        assert_ne!(replacement.epoch, source.epoch);
        f.player = Actor {
            generation: 1,
            scene: 11,
            population: 22,
            assembly: 33,
            channel: Some(Channel {
                action: 400,
                key: target,
            }),
            ..Actor::default()
        };
        assert!(!f.remove(target));
        f.player.channel = None;
        f.player.attack_key = Some(target);
        f.player.attack_observed = 30;
        assert!(f.remove(target));
        assert_eq!(f.player.attack_key, None);
        assert_eq!(f.player.attack_observed, 0);
    }
    #[test]
    fn puppetmaster_feedback_allocator_never_evicts_or_wraps() {
        let mut f = field();
        for id in 1..=32 {
            f.allocate(Target::Enemy(id)).unwrap();
        }
        let before = f;
        assert!(f.allocate(Target::Enemy(33)).is_err());
        assert_eq!(f, before);
        let mut f = field();
        f.next_epoch = u64::MAX;
        let before = f;
        assert!(f.allocate(Target::Enemy(1)).is_err());
        assert_eq!(f, before);
    }
    #[test]
    fn puppetmaster_feedback_paid_ws_roundtrip_and_arrival_preserve_only_transit_clock() {
        let mut f = field();
        let key = f.allocate(Target::Enemy(1)).unwrap();
        f.player = Actor {
            generation: 3,
            scene: 11,
            population: 22,
            assembly: 33,
            decision_clock: 41,
            pending: Some(Receipt {
                action: 468,
                key,
                generation: 3,
                scene: 11,
                population: 22,
                assembly: 33,
                mp: 0,
                tp: 2177,
                fire: 2,
                optic: 2,
            }),
            ..Actor::default()
        };
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        let next = f.next_epoch;
        f.arrive();
        f.validate().unwrap();
        assert_eq!(f.next_epoch, next);
        assert_eq!(f.player.decision_clock, 41);
        assert_eq!(f.player.pending, None);
        assert!(f.cells.iter().all(|c| *c == Cell::default()));
        let mut wrong = f;
        wrong.player.attack_observed = 1;
        assert!(wrong.validate().is_err());
    }
}
