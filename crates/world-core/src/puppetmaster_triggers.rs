//! Optional triggered policy, separate from the frozen first adopted effects.
use crate::pets::{self, Recipient, Target};
pub const RECORD_SIZE: usize = 512;
pub const REACTIVE_SHIELD: u16 = 467;
pub const SOURCE: &str = include_str!("../content/campaign/puppetmaster_triggers.txt");
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.starts_with("PUP triggered attachment policy 1:")
        || !SOURCE.contains("Replicator466")
        || !SOURCE.contains("Reactive Shield467")
    {
        return Err("Invalid PAX policy".into());
    }
    Field::default().validate()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindPayment {
    pub stacks: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpikesReceipt {
    pub target: Target,
    pub fire: u8,
    pub optic: u8,
    pub power: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Actor {
    pub generation: u32,
    pub scene: u64,
    pub population: u64,
    pub assembly: u64,
    pub spikes_duration: u16,
    pub spikes_recast: u16,
    pub spikes_power: u16,
    pub replicator_recast: u16,
    pub blink_rng: u64,
    pub last_special_event: u64,
    pub last_special_reduced: bool,
    pub wind: Option<WindPayment>,
    pub spikes: Option<SpikesReceipt>,
}
impl Actor {
    pub fn bound(self, p: pets::State, assembly: u64) -> bool {
        self.generation == p.generation()
            && self.scene == p.scene()
            && self.population == p.population()
            && self.assembly == assembly
    }
    pub fn bind(&mut self, p: pets::State, assembly: u64) {
        if self.generation == p.generation()
            && self.assembly == assembly
            && self.scene == 0
            && self.population == 0
        {
            self.scene = p.scene();
            self.population = p.population();
        } else if !self.bound(p, assembly) {
            let owner = match p.owner() {
                Some(pets::Owner::Player) => 0x504c4159,
                Some(pets::Owner::Hostile(n)) => u64::from(n),
                None => 0,
            };
            let seed = crate::area::fingerprint(
                &[
                    b"PAX-Blink-1".as_slice(),
                    &p.generation().to_le_bytes(),
                    &assembly.to_le_bytes(),
                    &owner.to_le_bytes(),
                ]
                .concat(),
            ) | 1;
            *self = Self {
                generation: p.generation(),
                scene: p.scene(),
                population: p.population(),
                assembly,
                blink_rng: seed,
                ..Self::default()
            };
        }
    }
    pub fn blink(&mut self) -> bool {
        let mut x = self.blink_rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.blink_rng = x;
        x.wrapping_mul(2685821657736338717) % 100 < 80
    }
    pub fn tick(&mut self) {
        self.spikes_duration = self.spikes_duration.saturating_sub(1);
        if self.spikes_duration == 0 {
            self.spikes_power = 0;
        }
        self.spikes_recast = self.spikes_recast.saturating_sub(1);
        self.replicator_recast = self.replicator_recast.saturating_sub(1);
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
        self.player.last_special_event = 0;
        self.player.last_special_reduced = false;
        self.player.wind = None;
        self.player.spikes = None;
        self.hostile = Actor::default();
    }
    pub fn validate(self) -> Result<(), String> {
        if !self.adopted && self != Self::default() {
            return Err("Unadopted PAX contains runtime".into());
        }
        for a in [self.player, self.hostile] {
            if a.generation == 0 {
                if a != Actor::default() {
                    return Err("Unbound PAX contains effects".into());
                }
                continue;
            }
            if a.assembly == 0
                || a.blink_rng == 0
                || (a.scene == 0) != (a.population == 0)
                || a.scene == 0
                    && (a.wind.is_some()
                        || a.spikes.is_some()
                        || a.last_special_event != 0
                        || a.last_special_reduced)
                || a.spikes_duration > 3600
                || a.spikes_recast > 3600
                || a.replicator_recast > 3600
                || a.spikes_power > 40
                || a.last_special_event == 0 && a.last_special_reduced
                || (a.spikes_duration == 0) != (a.spikes_power == 0)
            {
                return Err("Invalid PAX binding, clock or finite effect".into());
            }
            if let Some(w) = a.wind {
                if !(1..=3).contains(&w.stacks) || a.replicator_recast == 0 || a.spikes.is_some() {
                    return Err("Invalid captured PAX Wind".into());
                }
            }
            if let Some(r) = a.spikes {
                if !(1..=3).contains(&r.fire)
                    || !(1..=2).contains(&r.optic)
                    || r.power != (5 + 5 * u16::from(r.fire)) * u16::from(r.optic)
                    || a.spikes_recast == 0
                {
                    return Err("Invalid captured PAX Fire".into());
                }
            }
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; 512] {
        let mut b = [0; 512];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"PAX1");
        b[4] = 1;
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        for (a, start) in [(self.player, 64), (self.hostile, 256)] {
            let mut w = Writer {
                b: &mut b[start..start + 192],
                n: 0,
            };
            w.u32(a.generation);
            w.u64(a.scene);
            w.u64(a.population);
            w.u64(a.assembly);
            w.u16(a.spikes_duration);
            w.u16(a.spikes_recast);
            w.u16(a.spikes_power);
            w.u16(a.replicator_recast);
            w.u64(a.blink_rng);
            w.u64(a.last_special_event);
            w.u8(u8::from(a.last_special_reduced));
            w.u8(a.wind.map_or(0, |w| w.stacks));
            w.u8(u8::from(a.spikes.is_some()));
            if let Some(r) = a.spikes {
                w.target(r.target);
                w.u8(r.fire);
                w.u8(r.optic);
                w.u16(r.power);
            }
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != 512 {
            return Err("PAX record length".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"PAX1" || b[4] != 1 || b[8..16] != identity().to_le_bytes() {
            return Err("PAX header/policy".into());
        }
        let mut f = Self {
            adopted: true,
            ..Self::default()
        };
        for (a, start) in [(&mut f.player, 64), (&mut f.hostile, 256)] {
            let mut r = Reader {
                b: &b[start..start + 192],
                n: 0,
            };
            a.generation = r.u32();
            a.scene = r.u64();
            a.population = r.u64();
            a.assembly = r.u64();
            a.spikes_duration = r.u16();
            a.spikes_recast = r.u16();
            a.spikes_power = r.u16();
            a.replicator_recast = r.u16();
            a.blink_rng = r.u64();
            a.last_special_event = r.u64();
            a.last_special_reduced = match r.u8() {
                0 => false,
                1 => true,
                _ => return Err("PAX event match flag".into()),
            };
            let n = r.u8();
            if n != 0 {
                a.wind = Some(WindPayment { stacks: n });
            }
            match r.u8() {
                0 => {}
                1 => {
                    a.spikes = Some(SpikesReceipt {
                        target: r.target()?,
                        fire: r.u8(),
                        optic: r.u8(),
                        power: r.u16(),
                    })
                }
                _ => return Err("PAX spikes receipt tag".into()),
            }
        }
        f.validate()?;
        if f.encode().as_slice() != b {
            return Err("PAX noncanonical reserved bytes".into());
        }
        Ok(f)
    }
}
struct Writer<'a> {
    b: &'a mut [u8],
    n: usize,
}
impl Writer<'_> {
    fn put(&mut self, b: &[u8]) {
        self.b[self.n..self.n + b.len()].copy_from_slice(b);
        self.n += b.len();
    }
    fn u8(&mut self, n: u8) {
        self.put(&[n]);
    }
    fn u16(&mut self, n: u16) {
        self.put(&n.to_le_bytes());
    }
    fn u32(&mut self, n: u32) {
        self.put(&n.to_le_bytes());
    }
    fn u64(&mut self, n: u64) {
        self.put(&n.to_le_bytes());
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
struct Reader<'a> {
    b: &'a [u8],
    n: usize,
}
impl Reader<'_> {
    fn get<const N: usize>(&mut self) -> [u8; N] {
        let b = self.b[self.n..self.n + N].try_into().unwrap();
        self.n += N;
        b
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
            _ => return Err("PAX target".into()),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_triggers_fixed_canonical_no_adoption_seed() {
        let mut f = Field::default();
        assert_eq!(f.encode(), [0; 512]);
        assert!(f.adopt());
        assert_eq!(f.player.blink_rng, 0);
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        let mut b = f.encode();
        b[511] = 1;
        assert!(Field::decode(&b).is_err());
    }
}
