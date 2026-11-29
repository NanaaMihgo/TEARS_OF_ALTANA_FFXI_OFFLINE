//! Separately adopted damage feedback; no changes to frozen earlier records.
use crate::{
    pets::{self, Owner},
    puppetmaster_damage_catalog as catalog,
    skillchains::Element,
};

pub const RECORD_SIZE: usize = 1024;
const ACCURACY_SEED: u64 = 0x5044_4d31_4143_4331;
pub const SOURCE: &str = catalog::SOURCE;
pub fn identity() -> u64 {
    catalog::identity()
}
pub fn validate_definition() -> Result<(), String> {
    catalog::validate_definition()?;
    Field::default().validate()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SteamFamily {
    Slashing = 1,
    Piercing,
    Blunt,
    Magic,
}
impl SteamFamily {
    pub fn label(self) -> &'static str {
        match self {
            Self::Slashing => "Slashing",
            Self::Piercing => "Piercing",
            Self::Blunt => "Blunt",
            Self::Magic => "Magic",
        }
    }
    fn decode(n: u8) -> Result<Self, String> {
        match n {
            1 => Ok(Self::Slashing),
            2 => Ok(Self::Piercing),
            3 => Ok(Self::Blunt),
            4 => Ok(Self::Magic),
            _ => Err("Unknown PDM Steam family".into()),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SteamMemory {
    pub family: SteamFamily,
    pub count: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PhysicalForm {
    Slashing = 1,
    Piercing,
    Blunt,
    HandToHand,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DamageFlavor {
    #[default]
    Unknown,
    Physical(PhysicalForm),
    Magical(Option<Element>),
    Breath(Option<Element>),
    Fixed,
}
impl DamageFlavor {
    pub fn steam_family(self) -> Option<SteamFamily> {
        match self {
            Self::Physical(PhysicalForm::Slashing) => Some(SteamFamily::Slashing),
            Self::Physical(PhysicalForm::Piercing) => Some(SteamFamily::Piercing),
            Self::Physical(PhysicalForm::Blunt | PhysicalForm::HandToHand) => {
                Some(SteamFamily::Blunt)
            }
            Self::Magical(_) => Some(SteamFamily::Magic),
            Self::Unknown | Self::Breath(_) | Self::Fixed => None,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PacketRole {
    #[default]
    Primary,
    Additional,
    Skillchain,
    Retaliation,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IncomingV2 {
    pub base: crate::puppetmaster_effects::Incoming,
    pub flavor: DamageFlavor,
    pub role: PacketRole,
}

/// Pure pre-packet quote: the third and later same-family packets qualify.
pub fn steam_percent(
    memory: Option<SteamMemory>,
    family: SteamFamily,
    water: u8,
    optic: u8,
) -> u16 {
    if !(1..=3).contains(&water)
        || !(1..=2).contains(&optic)
        || !memory.is_some_and(|m| m.family == family && (2..=3).contains(&m.count))
    {
        return 0;
    }
    (25 + 5 * u16::from(water) + 3 * u16::from(water) * u16::from(optic - 1)).min(50)
}
/// Tactical's xorshift64 algorithm, with the same upper32 output.
pub fn next_rng(mut rng: u64) -> (u64, u32) {
    rng ^= rng << 13;
    rng ^= rng >> 7;
    rng ^= rng << 17;
    (rng, (rng >> 32) as u32)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Actor {
    pub owner: Option<Owner>,
    pub generation: u32,
    pub scene: u64,
    pub population: u64,
    pub assembly: u64,
    pub volt_rng: u64,
    pub steam: Option<SteamMemory>,
}
impl Actor {
    pub fn bound(self, p: pets::State, assembly: u64) -> bool {
        p.present()
            && self.generation != 0
            && self.owner == p.owner()
            && self.generation == p.generation()
            && self.scene == p.scene()
            && self.population == p.population()
            && self.assembly == assembly
    }
    pub fn bind(&mut self, p: pets::State, assembly: u64) {
        if !p.present() || p.generation() == 0 || p.owner().is_none() || assembly == 0 {
            *self = Self::default();
            return;
        }
        if self.owner == p.owner() && self.generation == p.generation() && self.assembly == assembly
        {
            if self.scene != p.scene() || self.population != p.population() {
                self.steam = None;
            }
            self.scene = p.scene();
            self.population = p.population();
        } else {
            *self = Self {
                owner: p.owner(),
                generation: p.generation(),
                scene: p.scene(),
                population: p.population(),
                assembly,
                ..Self::default()
            };
        }
    }
    pub fn arrive(&mut self) {
        self.scene = 0;
        self.population = 0;
        self.steam = None;
    }
    /// The caller has authenticated one eligible actual contact, not a query.
    pub fn roll_percent(&mut self, chance: u8) -> bool {
        if self.generation == 0
            || self.owner.is_none()
            || self.assembly == 0
            || self.scene == 0
            || self.population == 0
            || chance > 100
        {
            return false;
        }
        if self.volt_rng == 0 {
            let (tag, id) = match self.owner {
                Some(Owner::Player) => (1u8, 0u32),
                Some(Owner::Hostile(id)) => (2, id),
                None => return false,
            };
            self.volt_rng = crate::area::fingerprint(
                &[
                    b"PDM-Volt-1".as_slice(),
                    &[tag],
                    &id.to_le_bytes(),
                    &self.generation.to_le_bytes(),
                    &self.assembly.to_le_bytes(),
                ]
                .concat(),
            ) | 1;
        }
        let (next, n) = next_rng(self.volt_rng);
        self.volt_rng = next;
        n % 100 < u32::from(chance)
    }
    /// Only a committed positive HP result may alter victim-owned memory.
    pub fn observe(&mut self, family: Option<SteamFamily>, actual: u16) {
        if actual == 0 {
            return;
        }
        self.steam = family.map(|family| SteamMemory {
            family,
            count: self
                .steam
                .filter(|m| m.family == family)
                .map_or(1, |m| m.count.saturating_add(1).min(3)),
        });
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    adopted: bool,
    accuracy_rng: u64,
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
    pub fn accuracy_rng(&self) -> u64 {
        self.accuracy_rng
    }
    /// Called only for an actual Smoke-affected roll without the SKL stream.
    pub fn roll_accuracy(&mut self, chance: u8) -> bool {
        if !self.adopted {
            return false;
        }
        if self.accuracy_rng == 0 {
            self.accuracy_rng = ACCURACY_SEED;
        }
        let (next, n) = next_rng(self.accuracy_rng);
        self.accuracy_rng = next;
        n % 100 < u32::from(chance)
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
        self.player.arrive();
        self.hostile = Actor::default();
    }
    pub fn validate(self) -> Result<(), String> {
        if !self.adopted {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Unadopted PDM contains runtime".into())
            };
        }
        for (a, hostile) in [(self.player, false), (self.hostile, true)] {
            if a.generation == 0 {
                if a != Actor::default() {
                    return Err("Unbound PDM actor contains runtime".into());
                }
                continue;
            }
            if a.assembly == 0
                || (a.scene == 0) != (a.population == 0)
                || a.scene == 0 && a.steam.is_some()
                || hostile && a.scene == 0
                || !matches!(
                    (hostile, a.owner),
                    (false, Some(Owner::Player)) | (true, Some(Owner::Hostile(1..=u32::MAX)))
                )
                || a.steam.is_some_and(|m| !(1..=3).contains(&m.count))
            {
                return Err("Invalid PDM owner/binding/Steam memory".into());
            }
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"PDM1");
        b[4] = 1;
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[32..40].copy_from_slice(&self.accuracy_rng.to_le_bytes());
        for (a, start) in [(self.player, 64), (self.hostile, 320)] {
            let b = &mut b[start..start + 256];
            b[..4].copy_from_slice(&a.generation.to_le_bytes());
            let (tag, id) = match a.owner {
                None => (0, 0),
                Some(Owner::Player) => (1, 0),
                Some(Owner::Hostile(id)) => (2, id),
            };
            b[4] = tag;
            b[5..9].copy_from_slice(&id.to_le_bytes());
            for (start, n) in [
                (9, a.scene),
                (17, a.population),
                (25, a.assembly),
                (33, a.volt_rng),
            ] {
                b[start..start + 8].copy_from_slice(&n.to_le_bytes());
            }
            if let Some(m) = a.steam {
                b[41] = 1;
                b[42] = m.family as u8;
                b[43] = m.count;
            }
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("PDM record length".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"PDM1" || b[4] != 1 || b[8..16] != identity().to_le_bytes() {
            return Err("PDM header/revision/policy".into());
        }
        let mut f = Self {
            adopted: true,
            accuracy_rng: u64::from_le_bytes(b[32..40].try_into().unwrap()),
            ..Self::default()
        };
        for (a, start) in [(&mut f.player, 64), (&mut f.hostile, 320)] {
            let b = &b[start..start + 256];
            a.generation = u32::from_le_bytes(b[..4].try_into().unwrap());
            a.owner = match (b[4], u32::from_le_bytes(b[5..9].try_into().unwrap())) {
                (0, 0) => None,
                (1, 0) => Some(Owner::Player),
                (2, id) if id > 0 => Some(Owner::Hostile(id)),
                _ => return Err("PDM owner encoding".into()),
            };
            let n = |start: usize| u64::from_le_bytes(b[start..start + 8].try_into().unwrap());
            a.scene = n(9);
            a.population = n(17);
            a.assembly = n(25);
            a.volt_rng = n(33);
            a.steam = match b[41] {
                0 => None,
                1 => Some(SteamMemory {
                    family: SteamFamily::decode(b[42])?,
                    count: b[43],
                }),
                _ => return Err("PDM Steam tag".into()),
            };
        }
        f.validate()?;
        if f.encode().as_slice() != b {
            return Err("PDM noncanonical reserved bytes".into());
        }
        Ok(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn field() -> Field {
        let mut f = Field::default();
        f.adopt();
        f.player = Actor {
            owner: Some(Owner::Player),
            generation: 3,
            scene: 11,
            population: 22,
            assembly: 33,
            ..Actor::default()
        };
        f
    }
    #[test]
    fn puppetmaster_damage_canonical_extent_adoption_and_corrupt_reserved_rejection() {
        let mut f = Field::default();
        assert_eq!(f.encode(), [0; 1024]);
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        assert!(f.adopt());
        assert!(!f.adopt());
        assert_eq!(f.player, Actor::default());
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        f = field();
        f.player.observe(Some(SteamFamily::Magic), 17);
        f.player.roll_percent(35);
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        for offset in [5, 16, 40, 63, 64 + 44, 319, 320 + 44, 575, 576, 1023] {
            let mut b = f.encode();
            b[offset] = 1;
            assert!(Field::decode(&b).is_err(), "offset{offset}");
        }
        for (offset, n) in [
            (64 + 41, 2),
            (64 + 42, 0),
            (64 + 42, 5),
            (64 + 43, 0),
            (64 + 43, 4),
        ] {
            let mut b = f.encode();
            b[offset] = n;
            assert!(Field::decode(&b).is_err());
        }
        let mut b = f.encode();
        b[64 + 41] = 0;
        assert!(Field::decode(&b).is_err());
        assert!(Field::decode(&b[..1023]).is_err());
        let absent = Field {
            player: f.player,
            ..Field::default()
        };
        assert!(absent.validate().is_err());
    }
    #[test]
    fn puppetmaster_damage_steam_quotes_are_pure_commits_require_positive_hp() {
        let mut a = field().player;
        for expected in [0, 0, 30, 30] {
            let before = a;
            assert_eq!(steam_percent(a.steam, SteamFamily::Blunt, 1, 1), expected);
            assert_eq!(a, before);
            a.observe(Some(SteamFamily::Blunt), 1);
        }
        assert_eq!(a.steam.unwrap().count, 3);
        assert_eq!(steam_percent(a.steam, SteamFamily::Blunt, 3, 2), 49);
        let before = a;
        a.observe(None, 0);
        assert_eq!(a, before);
        a.observe(Some(SteamFamily::Magic), 1);
        assert_eq!(a.steam.unwrap().count, 1);
        a.observe(None, 1);
        assert_eq!(a.steam, None);
        assert_eq!(
            DamageFlavor::Physical(PhysicalForm::HandToHand).steam_family(),
            Some(SteamFamily::Blunt)
        );
        assert_eq!(
            DamageFlavor::Magical(None).steam_family(),
            Some(SteamFamily::Magic)
        );
        for f in [
            DamageFlavor::Unknown,
            DamageFlavor::Fixed,
            DamageFlavor::Breath(Some(Element::Fire)),
        ] {
            assert_eq!(f.steam_family(), None);
        }
    }
    #[test]
    fn puppetmaster_damage_volt_lazy_stream_two_continues_and_arrival() {
        let mut absent = Actor::default();
        assert!(!absent.roll_percent(50));
        assert_eq!(absent, Actor::default());
        let mut f = field();
        let before = f;
        assert_eq!(f.player.volt_rng, 0);
        f.validate().unwrap();
        assert_eq!(f, before);
        let mut uninterrupted = f;
        let expected: Vec<_> = (0..20)
            .map(|_| uninterrupted.player.roll_percent(35))
            .collect();
        assert_eq!(
            &expected[..7],
            &[true, false, true, true, false, true, false]
        );
        let mut actual = Vec::new();
        for _ in 0..2 {
            for _ in 0..7 {
                actual.push(f.player.roll_percent(35));
            }
            f = Field::decode(&f.encode()).unwrap();
        }
        for _ in 0..6 {
            actual.push(f.player.roll_percent(35));
        }
        assert_eq!(actual, expected);
        assert_eq!(f, uninterrupted);
        assert!(actual.contains(&true) && actual.contains(&false));
        f.player.observe(Some(SteamFamily::Blunt), 1);
        let rng = f.player.volt_rng;
        f.hostile = Actor {
            owner: Some(Owner::Hostile(9)),
            ..f.player
        };
        f.arrive();
        assert_eq!(f.player.volt_rng, rng);
        assert_eq!(f.player.steam, None);
        assert_eq!(f.hostile, Actor::default());
        let transit = f;
        assert!(!f.player.roll_percent(50));
        assert_eq!(f, transit);
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        let mut actor = field().player;
        actor.volt_rng = 1;
        assert_eq!(next_rng(1), (1082269761, 0));
        assert!(actor.roll_percent(1));
        assert_eq!(actor.volt_rng, 1082269761);
    }
    #[test]
    fn puppetmaster_damage_real_binding_seeds_only_contact_and_replacement_resets() {
        let mut pet = pets::State::default();
        assert!(pet
            .admit(
                pets::Admission::called(
                    Owner::Player,
                    crate::puppetmaster::FIRST_PROFILE,
                    50,
                    11,
                    22
                )
                .unwrap()
            )
            .unwrap());
        let mut actor = Actor::default();
        actor.bind(pet, 33);
        assert!(actor.bound(pet, 33));
        assert_eq!(actor.volt_rng, 0);
        actor.observe(Some(SteamFamily::Magic), 1);
        actor.roll_percent(35);
        let rng = actor.volt_rng;
        actor.bind(pet, 33);
        assert_eq!(actor.volt_rng, rng);
        assert!(actor.steam.is_some());
        pet.arrive();
        actor.arrive();
        assert!(pet.place(44, 55, glam::Vec3::ZERO, 0.));
        actor.bind(pet, 33);
        assert!(actor.bound(pet, 33));
        assert_eq!(actor.volt_rng, rng);
        assert_eq!(actor.steam, None);
        actor.bind(pet, 34);
        assert_eq!(actor.volt_rng, 0);
        actor.roll_percent(35);
        pet.retire();
        assert!(pet
            .admit(
                pets::Admission::called(
                    Owner::Player,
                    crate::puppetmaster::FIRST_PROFILE,
                    50,
                    44,
                    55
                )
                .unwrap()
            )
            .unwrap());
        actor.bind(pet, 34);
        assert_eq!(actor.volt_rng, 0);
        assert_eq!(actor.steam, None);
    }
    #[test]
    fn puppetmaster_damage_smoke_accuracy_lazy_known_stream_two_continues_and_arrival() {
        let mut absent = Field::default();
        assert!(!absent.roll_accuracy(95));
        assert_eq!(absent.accuracy_rng(), 0);
        assert_eq!(absent.encode(), [0; RECORD_SIZE]);
        absent.adopt();
        assert_eq!(absent.accuracy_rng(), 0);
        assert_eq!(&absent.encode()[32..40], &[0; 8]);
        assert_eq!(Field::decode(&absent.encode()).unwrap(), absent);

        let mut f = field();
        let before = f;
        assert_eq!(f.accuracy_rng(), 0);
        f.validate().unwrap();
        assert_eq!(f, before);
        let mut uninterrupted = f;
        let expected: Vec<_> = (0..14).map(|_| uninterrupted.roll_accuracy(50)).collect();
        assert_eq!(
            &expected[..7],
            &[false, true, false, false, false, true, false]
        );
        let mut actual = Vec::new();
        for _ in 0..2 {
            for _ in 0..7 {
                actual.push(f.roll_accuracy(50));
                if actual.len() == 1 {
                    assert_eq!(f.accuracy_rng(), 11238617684593158647);
                }
            }
            f = Field::decode(&f.encode()).unwrap();
        }
        assert_eq!(actual, expected);
        assert_eq!(f, uninterrupted);
        assert_eq!(f.player.volt_rng, 0, "Smoke does not seed Volt");
        let accuracy = f.accuracy_rng();
        f.player.roll_percent(50);
        assert_ne!(f.player.volt_rng, 0);
        assert_eq!(f.accuracy_rng(), accuracy, "Volt does not advance Smoke");
        assert_eq!(&f.encode()[32..40], &accuracy.to_le_bytes());
        f.player = Actor::default();
        f.arrive();
        assert_eq!(
            f.accuracy_rng(),
            accuracy,
            "retire/arrival preserve Smoke continuation"
        );
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        let mut corrupt = f.encode();
        corrupt[40] = 1;
        assert!(Field::decode(&corrupt).is_err());
    }
}
