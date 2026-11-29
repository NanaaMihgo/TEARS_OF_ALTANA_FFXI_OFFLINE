//! Adopted automaton effects. All coefficients are explicit authored policy,
//! independent of the frozen PUP1 identities and resource/payment records.
use crate::pets::{Recipient, Target};
pub const RECORD_SIZE: usize = 1024;
pub const SOURCE: &str = include_str!("../content/campaign/puppetmaster_effects.txt");
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.starts_with("PUP adopted-effects policy 1: authored")
        || !SOURCE.contains("Replicator466")
        || RECORD_SIZE != 1024
    {
        return Err("Invalid adopted automaton policy".into());
    }
    Field::default().validate()
}
pub const REPLICATOR: u16 = 466;
pub const EFFECT_DURATION: u16 = 3600;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum DamageKind {
    #[default]
    Physical,
    Magical,
    Periodic,
    HpCost,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AttackKind {
    #[default]
    Unknown,
    Melee,
    Ranged,
    Spell,
    Special,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Incoming {
    pub attack: AttackKind,
    pub event: u64,
    pub source: Option<Target>,
    pub action: u16,
    pub kind: DamageKind,
    pub amount: u16,
    pub area: bool,
    pub retaliation: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreparedHit {
    pub amount: u16,
    pub intercepted: bool,
    pub(crate) incoming: Incoming,
    pub(crate) victim: Option<Recipient>,
    pub(crate) reflect: u16,
    pub(crate) signature: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    pub source: Target,
    pub action: u16,
    pub kind: DamageKind,
    pub count: u8,
    pub remaining: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Augment {
    pub action: u16,
    pub mp: u16,
    pub tp: u16,
    pub fire: u8,
    pub ice: u8,
    pub optic: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplicatorReceipt {
    pub target: Target,
    pub generation: u32,
    pub scene: u64,
    pub population: u64,
    pub assembly: u64,
    pub shadows: u8,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Actor {
    pub generation: u32,
    pub scene: u64,
    pub population: u64,
    pub assembly: u64,
    pub shadows: u8,
    pub shadow_duration: u16,
    pub replicator_clock: u16,
    pub memory: [Option<Memory>; 8],
    pub augment: Option<Augment>,
    pub pending: Option<ReplicatorReceipt>,
}
impl Actor {
    pub fn bound(self, p: crate::pets::State, a: u64) -> bool {
        self.generation == p.generation()
            && self.scene == p.scene()
            && self.population == p.population()
            && self.assembly == a
    }
    pub fn bind(&mut self, p: crate::pets::State, a: u64) {
        if self.generation == p.generation()
            && self.assembly == a
            && self.scene == 0
            && self.population == 0
        {
            self.scene = p.scene();
            self.population = p.population();
        } else if !self.bound(p, a) {
            *self = Self {
                generation: p.generation(),
                scene: p.scene(),
                population: p.population(),
                assembly: a,
                ..Self::default()
            };
        }
    }
    pub fn tick(&mut self) {
        self.shadow_duration = self.shadow_duration.saturating_sub(1);
        if self.shadow_duration == 0 {
            self.shadows = 0;
        }
        self.replicator_clock = self.replicator_clock.saturating_sub(1);
        for memory in &mut self.memory {
            if let Some(m) = memory {
                m.remaining = m.remaining.saturating_sub(1);
                if m.remaining == 0 {
                    *memory = None;
                }
            }
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    adopted: bool,
    pub player: Actor,
    pub hostile: Actor,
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
            true
        }
    }
    pub fn arrive(&mut self) {
        self.player.scene = 0;
        self.player.population = 0;
        self.player.memory = [None; 8];
        self.player.pending = None;
        self.player.augment = None;
        self.hostile = Actor::default();
    }
    pub fn validate(self) -> Result<(), String> {
        if !self.adopted && self != Self::default() {
            return Err("Unadopted PAE contains runtime effects".into());
        }
        for a in [self.player, self.hostile] {
            if a.generation == 0 {
                if a != Actor::default() {
                    return Err("Unbound PAE actor contains effects".into());
                }
                continue;
            }
            if (a.scene == 0) != (a.population == 0)
                || a.scene == 0
                    && (a.memory.iter().any(Option::is_some)
                        || a.pending.is_some()
                        || a.augment.is_some())
                || a.assembly == 0
                || a.shadows > 6
                || a.shadow_duration > EFFECT_DURATION
                || (a.shadows == 0) != (a.shadow_duration == 0)
                || a.replicator_clock > 1800
            {
                return Err("Invalid PAE actor binding or clock".into());
            }
            for (index, memory) in a.memory.iter().enumerate() {
                let Some(m) = memory else {
                    continue;
                };
                if a.memory[..index].iter().flatten().any(|old| {
                    old.source == m.source && old.action == m.action && old.kind == m.kind
                }) {
                    return Err("Duplicate PAE adaptive signature".into());
                }
                if m.action == 0
                    || m.count == 0
                    || m.count > 3
                    || m.remaining == 0
                    || m.remaining > EFFECT_DURATION
                    || matches!(m.kind, DamageKind::Periodic | DamageKind::HpCost)
                {
                    return Err("Invalid PAE adaptive memory".into());
                }
            }
            if let Some(x) = a.augment {
                if crate::puppetmaster::Action::decode(x.action).is_none()
                    || x.fire > 3
                    || x.ice > 3
                    || !(1..=2).contains(&x.optic)
                {
                    return Err("Invalid PAE paid augmentation".into());
                }
            }
            if let Some(r) = a.pending {
                if r.generation != a.generation
                    || r.scene != a.scene
                    || r.population != a.population
                    || r.assembly != a.assembly
                    || r.shadows == 0
                    || r.shadows > 6
                    || a.replicator_clock == 0
                    || a.augment.is_some()
                {
                    return Err("Invalid PAE Replicator payment receipt".into());
                }
            }
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"PAE1");
        b[4] = 1;
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        for (a, start) in [(self.player, 64), (self.hostile, 512)] {
            let mut w = Codec {
                b: &mut b[start..start + 448],
                n: 0,
            };
            w.u32(a.generation);
            w.u64(a.scene);
            w.u64(a.population);
            w.u64(a.assembly);
            w.u8(a.shadows);
            w.u16(a.shadow_duration);
            w.u16(a.replicator_clock);
            for memory in a.memory {
                w.u8(u8::from(memory.is_some()));
                if let Some(m) = memory {
                    w.target(m.source);
                    w.u16(m.action);
                    w.u8(m.kind as u8);
                    w.u8(m.count);
                    w.u16(m.remaining);
                } else {
                    w.n += 15;
                }
            }
            w.u8(u8::from(a.augment.is_some()));
            if let Some(x) = a.augment {
                w.u16(x.action);
                w.u16(x.mp);
                w.u16(x.tp);
                w.u8(x.fire);
                w.u8(x.ice);
                w.u8(x.optic);
            } else {
                w.n += 9;
            }
            w.u8(u8::from(a.pending.is_some()));
            if let Some(r) = a.pending {
                w.target(r.target);
                w.u32(r.generation);
                w.u64(r.scene);
                w.u64(r.population);
                w.u64(r.assembly);
                w.u8(r.shadows);
            }
        }
        b
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("PAE record length".into());
        }
        if bytes.iter().all(|x| *x == 0) {
            return Ok(Self::default());
        }
        if &bytes[..4] != b"PAE1" || bytes[4] != 1 || bytes[8..16] != identity().to_le_bytes() {
            return Err("PAE header".into());
        }
        let mut f = Self {
            adopted: true,
            ..Self::default()
        };
        for (a, start) in [(&mut f.player, 64), (&mut f.hostile, 512)] {
            let mut r = Read {
                b: &bytes[start..start + 448],
                n: 0,
            };
            a.generation = r.u32();
            a.scene = r.u64();
            a.population = r.u64();
            a.assembly = r.u64();
            a.shadows = r.u8();
            a.shadow_duration = r.u16();
            a.replicator_clock = r.u16();
            for memory in &mut a.memory {
                match r.u8() {
                    0 => r.n += 15,
                    1 => {
                        let source = r.target()?;
                        let action = r.u16();
                        let kind = match r.u8() {
                            0 => DamageKind::Physical,
                            1 => DamageKind::Magical,
                            _ => return Err("PAE memory kind".into()),
                        };
                        *memory = Some(Memory {
                            source,
                            action,
                            kind,
                            count: r.u8(),
                            remaining: r.u16(),
                        });
                    }
                    _ => return Err("PAE memory tag".into()),
                }
            }
            match r.u8() {
                0 => r.n += 9,
                1 => {
                    a.augment = Some(Augment {
                        action: r.u16(),
                        mp: r.u16(),
                        tp: r.u16(),
                        fire: r.u8(),
                        ice: r.u8(),
                        optic: r.u8(),
                    })
                }
                _ => return Err("PAE augmentation tag".into()),
            }
            match r.u8() {
                0 => {}
                1 => {
                    a.pending = Some(ReplicatorReceipt {
                        target: r.target()?,
                        generation: r.u32(),
                        scene: r.u64(),
                        population: r.u64(),
                        assembly: r.u64(),
                        shadows: r.u8(),
                    })
                }
                _ => return Err("PAE receipt tag".into()),
            }
        }
        f.validate()?;
        if f.encode().as_slice() != bytes {
            return Err("Noncanonical PAE reserved bytes".into());
        }
        Ok(f)
    }
}
struct Codec<'a> {
    b: &'a mut [u8],
    n: usize,
}
impl Codec<'_> {
    fn put(&mut self, b: &[u8]) {
        self.b[self.n..self.n + b.len()].copy_from_slice(b);
        self.n += b.len();
    }
    fn u8(&mut self, x: u8) {
        self.put(&[x]);
    }
    fn u16(&mut self, x: u16) {
        self.put(&x.to_le_bytes());
    }
    fn u32(&mut self, x: u32) {
        self.put(&x.to_le_bytes());
    }
    fn u64(&mut self, x: u64) {
        self.put(&x.to_le_bytes());
    }
    fn target(&mut self, t: Target) {
        let (tag, n, g) = match t {
            Target::Enemy(n) => (0, n, 0),
            Target::Friendly(Recipient::Player) => (1, 0, 0),
            Target::Friendly(Recipient::Companion(m)) => (2, m as u32, 0),
            Target::Friendly(Recipient::PlayerPet { generation }) => (3, 0, generation),
            Target::Friendly(Recipient::HostilePet { owner, generation }) => (4, owner, generation),
        };
        self.u8(tag);
        self.u32(n);
        self.u32(g);
    }
}
struct Read<'a> {
    b: &'a [u8],
    n: usize,
}
impl Read<'_> {
    fn get<const N: usize>(&mut self) -> [u8; N] {
        let x = self.b[self.n..self.n + N].try_into().unwrap();
        self.n += N;
        x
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
    fn target(&mut self) -> Result<Target, String> {
        let t = self.u8();
        let n = self.u32();
        let g = self.u32();
        Ok(match (t, n, g) {
            (0, n, 0) if n > 0 => Target::Enemy(n),
            (1, 0, 0) => Target::Friendly(Recipient::Player),
            (2, n, 0) if (1..=6).contains(&n) => {
                Target::Friendly(Recipient::Companion(crate::party::Member::decode(n as u8)?))
            }
            (3, 0, generation) if generation > 0 => {
                Target::Friendly(Recipient::PlayerPet { generation })
            }
            (4, owner, generation) if owner > 0 && generation > 0 => {
                Target::Friendly(Recipient::HostilePet { owner, generation })
            }
            _ => return Err("PAE typed target".into()),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_effects_codec_is_fixed_and_canonical() {
        let mut f = Field::default();
        assert_eq!(f.encode(), [0; 1024]);
        assert!(f.adopt());
        assert!(!f.adopt());
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        let mut b = f.encode();
        b[1023] = 1;
        assert!(Field::decode(&b).is_err());
        assert!(Field::decode(&b[..1023]).is_err());
    }
}
